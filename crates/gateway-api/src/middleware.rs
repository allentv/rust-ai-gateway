use axum::Json;
use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::{self, StatusCode, header::AUTHORIZATION};
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::response::Response;
use std::sync::Arc;

use gateway_core::middleware::ValidatedApiKey;
use gateway_core::types::ChatRequest;

use crate::AppState;

/// Require a valid API key or JWT session token for all routes except
/// liveness/readiness probes, login endpoint, and static UI files.
pub(crate) async fn auth(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    // Public routes: liveness/readiness, login, invitation accept, UI static files
    if path == "/health"
        || path == "/ready"
        || path == "/v1/auth/login"
        || path.ends_with("/accept")
        || path == "/ui"
        || path.starts_with("/ui/")
    {
        return next.run(request).await;
    }
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok());

    // ── 1. Try API key authentication ──────────────────────────────────
    // KeyStore-first (database hash-and-lookup), then AuthManager, then legacy AuthValidator.
    let api_key_ok = if let Some(ks) = &state.key_store {
        let key = auth_header
            .and_then(|h| h.strip_prefix("Bearer "))
            .filter(|k| !k.is_empty());

        match key {
            Some(key) => match ks.validate_key(key).await {
                Ok(Some((key_id, label))) => {
                    let mut request = request;
                    request
                        .extensions_mut()
                        .insert(ValidatedApiKey { key_id, label });
                    return next.run(request).await;
                }
                Ok(None) => false,
                Err(err) => {
                    tracing::warn!("KeyStore auth failed: {}", err);
                    false
                }
            },
            None => false,
        }
    } else if let Some(am) = &state.auth_manager {
        match am.validate_api_key(auth_header) {
            Ok(validated) => {
                let mut request = request;
                if let Some(info) = validated {
                    request.extensions_mut().insert(ValidatedApiKey {
                        key_id: info.id.unwrap_or_default(),
                        label: info.prefix,
                    });
                }
                return next.run(request).await;
            }
            Err(_) => false,
        }
    } else {
        match state.auth.validate_api_key(auth_header) {
            Ok(validated_key) => {
                let mut request = request;
                if let Some(k) = validated_key {
                    request.extensions_mut().insert(ValidatedApiKey {
                        key_id: k.clone(),
                        label: k,
                    });
                }
                return next.run(request).await;
            }
            Err(_) => false,
        }
    };

    // ── 2. Try JWT Bearer token ───────────────────────────────────────
    if !api_key_ok
        && let Some(header) = auth_header
        && let Some(token) = header.strip_prefix("Bearer ")
        // Only attempt JWT if the token doesn't look like an API key
        && !token.starts_with("sk-")
        && !token.starts_with("gw_")
        && let Some(jwt) = &state.jwt
    {
        match jwt.validate_token(token) {
            Ok(claims) => {
                // JWT is valid — insert claims and allow request through
                let mut request = request;
                request.extensions_mut().insert(claims);
                return next.run(request).await;
            }
            Err(e) => {
                tracing::warn!("JWT auth failed: {}", e);
            }
        }
    }

    // ── 3. All auth methods failed ─────────────────────────────────────
    tracing::warn!("Auth failed: no valid API key or JWT token");
    state.instruments.error_count.add(
        1,
        &[
            opentelemetry::KeyValue::new("provider", "auth"),
            opentelemetry::KeyValue::new("error_type", "authentication_error"),
        ],
    );
    let body = Json(serde_json::json!({
        "error": {
            "type": "authentication_error",
            "message": "Invalid or missing credentials. Provide an API key (sk-...) or Bearer JWT token."
        }
    }));
    (StatusCode::UNAUTHORIZED, body).into_response()
}

/// Resolve the serving provider for this request and attach it to extensions,
/// then enforce per-key and per-provider rate limits (429 + Retry-After).
pub(crate) async fn rate_limit(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    // Per-key rate limit check (before body read; key is in extensions from auth).
    if let Some(key) = request.extensions().get::<ValidatedApiKey>()
        && let Err(err) = state.key_rate_limiter.check_rate_limit(&key.key_id).await
    {
        tracing::warn!(
            "Per-key rate limit exceeded for key_id '{}': {}",
            key.key_id,
            err
        );
        let body = Body::from(
            serde_json::json!({ "error": { "type": "rate_limit_exceeded", "message": err.to_string() } }).to_string(),
        );
        return Response::builder()
            .status(StatusCode::TOO_MANY_REQUESTS)
            .header("Retry-After", "60")
            .body(body)
            .unwrap();
    }

    // Opportunistically resolve the provider from the body; on failure fall
    // back to the default provider.
    let (parts, body) = request.into_parts();
    let bytes = match axum::body::to_bytes(body, 2 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to read request body"))
                .unwrap();
        }
    };
    let provider = serde_json::from_slice::<ChatRequest>(&bytes)
        .ok()
        .and_then(|chat| {
            state
                .router
                .resolve_provider(&chat)
                .ok()
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| state.router.default_provider_name().to_string());

    let request = Request::from_parts(parts, Body::from(bytes));

    let response = next.run(request).await;

    // Record request count per provider.
    state.instruments.request_count.add(
        1,
        &[
            opentelemetry::KeyValue::new("provider", provider.clone()),
            opentelemetry::KeyValue::new(
                "status",
                if response.status().is_success() {
                    "ok"
                } else {
                    "error"
                },
            ),
        ],
    );

    match state.rate_limiter.check_rate_limit(&provider).await {
        Ok(()) => response,
        Err(err) => {
            tracing::warn!("Rate limit exceeded for provider '{}': {}", provider, err);
            let body = Body::from(
                serde_json::json!({ "error": { "type": "rate_limit_exceeded", "message": err.to_string() } })
                    .to_string(),
            );
            Response::builder()
                .status(StatusCode::TOO_MANY_REQUESTS)
                .header("Retry-After", "60")
                .body(body)
                .unwrap()
        }
    }
}

/// Cache middleware: serve cached chat responses and populate cache for non-streaming requests.
pub(crate) async fn cache(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    // Only intercept POST requests with JSON content type.
    if request.method() != http::Method::POST
        || !request
            .headers()
            .get(http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|ct| ct.starts_with("application/json"))
            .unwrap_or(false)
    {
        return next.run(request).await;
    }

    let (parts, body) = request.into_parts();
    let body_bytes = match axum::body::to_bytes(body, 2 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to read request body"))
                .unwrap();
        }
    };

    let chat_request: ChatRequest = match serde_json::from_slice(&body_bytes) {
        Ok(req) => req,
        Err(_) => {
            // Not a valid chat request; pass through.
            let request = Request::from_parts(parts, Body::from(body_bytes));
            return next.run(request).await;
        }
    };

    // Streaming responses are never cached.
    let store_in_cache = !chat_request.stream;

    // Check cache for hit.
    if let Some(cached) = state.cache.get(&chat_request).await {
        tracing::debug!("Cache hit for model={}", chat_request.model);
        return Response::builder()
            .status(StatusCode::OK)
            .header(http::header::CONTENT_TYPE, "application/json")
            .body(Body::from(cached))
            .unwrap();
    }

    // Cache miss — forward to handler.
    let request = Request::from_parts(parts, Body::from(body_bytes));
    let response = next.run(request).await;

    // Store non-streaming OK responses in cache.
    if store_in_cache && response.status() == StatusCode::OK {
        let (resp_parts, resp_body) = response.into_parts();
        if let Ok(resp_bytes) = axum::body::to_bytes(resp_body, usize::MAX).await
            && !resp_bytes.is_empty()
        {
            if let Ok(chat_response) = serde_json::from_slice::<gateway_core::types::ChatResponse>(&resp_bytes) {
                state.cache.put(&chat_request, &chat_response).await;
            }
            return Response::from_parts(resp_parts, Body::from(resp_bytes));
        }
        return Response::from_parts(resp_parts, Body::empty());
    }

    response
}

/// Cost meter middleware: record usage and set x-tributary-* headers on non-streaming responses.
/// Placed between cache and handler so fresh responses get headers but cached responses don't.
pub(crate) async fn cost_meter(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    use axum::http::header::HeaderValue;

    // Only intercept POST requests with JSON content type.
    if request.method() != http::Method::POST
        || !request
            .headers()
            .get(http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|ct| ct.starts_with("application/json"))
            .unwrap_or(false)
    {
        return next.run(request).await;
    }

    let (parts, body) = request.into_parts();
    let body_bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to read request body"))
                .unwrap();
        }
    };

    // Gate on the body being a valid chat request; non-chat requests pass through.
    let chat_request: ChatRequest = match serde_json::from_slice(&body_bytes) {
        Ok(req) => req,
        Err(_) => {
            let request = Request::from_parts(parts, Body::from(body_bytes));
            return next.run(request).await;
        }
    };

    // Streaming responses don't get headers (headers commit before body streams).
    if chat_request.stream {
        let request = Request::from_parts(parts, Body::from(body_bytes));
        return next.run(request).await;
    }

    let request = Request::from_parts(parts, Body::from(body_bytes));

    // Measure latency around the handler (includes provider call).
    let start = std::time::Instant::now();
    let response = next.run(request).await;
    let duration_ms = start.elapsed().as_secs_f64();

    // Non-OK responses: record latency only.
    if response.status() != StatusCode::OK {
        let provider = chat_request.provider.as_deref().unwrap_or("unknown");
        state.instruments.request_duration.record(
            duration_ms,
            &[opentelemetry::KeyValue::new(
                "provider",
                provider.to_string(),
            )],
        );
        return response;
    }

    // Successful response: parse body for usage telemetry + optional headers.
    let (mut resp_parts, resp_body) = response.into_parts();
    let resp_bytes = match axum::body::to_bytes(resp_body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap();
        }
    };

    // Parse response JSON to extract usage data. The response is in
    // OpenAI-compatible format with a `choices` array and `usage` object.
    if let Ok(body) = serde_json::from_slice::<serde_json::Value>(&resp_bytes) {
        let provider = body
            .get("provider")
            .and_then(|v| v.as_str())
            .or(chat_request.provider.as_deref())
            .unwrap_or("unknown")
            .to_string();
        let model = body
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let usage = body.get("usage");
        let prompt_tokens = usage
            .and_then(|u| u.get("prompt_tokens"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let completion_tokens = usage
            .and_then(|u| u.get("completion_tokens"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        // Record usage telemetry (always, regardless of metering).
        state
            .usage_telemetry
            .record_request(&provider, prompt_tokens, completion_tokens)
            .await;

        // Record cost/OTel metrics and response headers when metering is enabled.
        if state.cost_meter.is_enabled() {
            let token_usage = gateway_core::types::TokenUsage {
                prompt_tokens: prompt_tokens as u32,
                completion_tokens: completion_tokens as u32,
                total_tokens: (prompt_tokens + completion_tokens) as u32,
            };
            let cost = gateway_core::pricing::estimate_cost_micros(&model, &token_usage);
            state.cost_meter.record_estimated_cost(cost).await;

            state.instruments.token_total.add(
                prompt_tokens,
                &[
                    opentelemetry::KeyValue::new("provider", provider.clone()),
                    opentelemetry::KeyValue::new("token_type", "input"),
                ],
            );
            state.instruments.token_total.add(
                completion_tokens,
                &[
                    opentelemetry::KeyValue::new("provider", provider.clone()),
                    opentelemetry::KeyValue::new("token_type", "output"),
                ],
            );
            state.instruments.cost_micros.add(
                cost,
                &[opentelemetry::KeyValue::new("provider", provider.clone())],
            );
            state.instruments.request_duration.record(
                duration_ms,
                &[opentelemetry::KeyValue::new("provider", provider.clone())],
            );

            let total_tokens = prompt_tokens + completion_tokens;
            resp_parts.headers.insert(
                "x-tributary-usage-input-tokens",
                HeaderValue::from(prompt_tokens),
            );
            resp_parts.headers.insert(
                "x-tributary-usage-output-tokens",
                HeaderValue::from(completion_tokens),
            );
            resp_parts.headers.insert(
                "x-tributary-usage-total-tokens",
                HeaderValue::from(total_tokens),
            );

            if state.cost_meter.has_cost_estimate() {
                resp_parts
                    .headers
                    .insert("x-tributary-cost-micros", HeaderValue::from(cost));
            }
        }
    }

    Response::from_parts(resp_parts, Body::from(resp_bytes))
}
