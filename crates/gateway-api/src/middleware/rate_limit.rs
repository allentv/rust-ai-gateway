use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

use gateway_core::key_store::budget::BudgetError;
use gateway_core::middleware::ValidatedApiKey;
use gateway_core::types::ChatRequest;
use gateway_events::types::GatewayEvent;

use super::RequestId;
use crate::AppState;

/// Resolve the serving provider for this request and attach it to extensions,
/// then enforce per-key and per-provider rate limits (429 + Retry-After).
pub(crate) async fn rate_limit(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    let rid = request
        .extensions()
        .get::<RequestId>()
        .map(|r| r.0.clone())
        .unwrap_or_default();

    if let Some(key) = request.extensions().get::<ValidatedApiKey>()
        && let Err(err) = state
            .key_rate_limiter
            .read()
            .await
            .check_rate_limit(&key.key_id)
            .await
    {
        tracing::warn!("Rate limit exceeded for key '{}': {}", key.key_id, err);
        state.event_bus.publish(GatewayEvent::RateLimitExceeded {
            request_id: rid,
            provider: "unknown".to_string(),
            retry_after_secs: 60,
        });
        let body = Body::from(
            serde_json::json!({ "error": { "type": "rate_limit_exceeded", "message": err.to_string() } }).to_string(),
        );
        return Response::builder()
            .status(StatusCode::TOO_MANY_REQUESTS)
            .header("Retry-After", "60")
            .body(body)
            .unwrap();
    }

    // Enforce per-key TPM and monthly budget limits from the usage tracker.
    if let Some(key) = request.extensions().get::<ValidatedApiKey>()
        && let Err(err) = state.key_usage.check(&key.key_id, chrono::Utc::now())
    {
        let err_type = match &err {
            BudgetError::TpmExceeded { .. } => "rate_limit_exceeded",
            BudgetError::BudgetExceeded { .. } => "budget_exceeded",
            _ => "rate_limit_exceeded",
        };
        // TPM denials carry an exact cooldown; budget/RPM denials report 0
        // and map to the 60-second default.
        let retry_after_secs = err.retry_after_secs().max(60);
        tracing::warn!(
            "Budget/rate limit exceeded for key '{}': {}",
            key.key_id,
            err
        );
        state.event_bus.publish(GatewayEvent::RateLimitExceeded {
            request_id: rid.clone(),
            provider: "unknown".to_string(),
            retry_after_secs,
        });
        let body =
            Body::from(serde_json::json!({ "error": { "type": err_type, "message": err.to_string() } }).to_string());
        return Response::builder()
            .status(StatusCode::TOO_MANY_REQUESTS)
            .header("Retry-After", retry_after_secs.to_string())
            .body(body)
            .unwrap();
    }

    // Key identity for post-response usage recording (request is consumed below).
    let key_id_for_usage = request
        .extensions()
        .get::<ValidatedApiKey>()
        .map(|k| k.key_id.clone());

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
    let chat_request = serde_json::from_slice::<ChatRequest>(&bytes).ok();
    let router_guard = state.router.read().await;
    let provider = chat_request
        .as_ref()
        .and_then(|chat| {
            router_guard
                .resolve_provider(chat)
                .ok()
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| router_guard.default_provider_name().to_string());
    drop(router_guard);

    let mut request = Request::from_parts(parts, Body::from(bytes));
    // Re-insert request_id into the new request parts.
    request.extensions_mut().insert(RequestId(rid.clone()));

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

    // Record per-key token/cost usage for successful non-streaming responses.
    // Streaming responses are never buffered (consuming the body breaks SSE),
    // so streamed traffic is not usage-recorded — a documented Phase-1
    // limitation.
    let response = if let Some(key_id) = key_id_for_usage.as_ref()
        && let Some(chat) = chat_request.as_ref()
        && !chat.stream
        && response.status().is_success()
    {
        let (resp_parts, resp_body) = response.into_parts();
        match axum::body::to_bytes(resp_body, 2 * 1024 * 1024).await {
            Ok(resp_bytes) => {
                if let Ok(body_val) = serde_json::from_slice::<serde_json::Value>(&resp_bytes) {
                    let usage = body_val.get("usage");
                    let prompt = usage
                        .and_then(|u| u.get("prompt_tokens"))
                        .and_then(|v| v.as_u64())
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0);
                    let completion = usage
                        .and_then(|u| u.get("completion_tokens"))
                        .and_then(|v| v.as_u64())
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0);
                    let total = prompt.saturating_add(completion);

                    let model = body_val
                        .get("model")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| chat.model.clone());
                    let model = if model.is_empty() {
                        "unknown".to_string()
                    } else {
                        model
                    };
                    let response_provider = body_val
                        .get("provider")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| chat.provider.clone())
                        .unwrap_or_else(|| "unknown".to_string());

                    let usage_rec = gateway_core::types::TokenUsage {
                        prompt_tokens: prompt,
                        completion_tokens: completion,
                        total_tokens: total,
                    };
                    // Pricing lookup is pure, so budget accounting always gets
                    // a cost estimate regardless of metering configuration.
                    let cost_micros = gateway_core::pricing::estimate_cost_micros(&model, &usage_rec);
                    tracing::debug!(
                        key_id = %key_id,
                        provider = %response_provider,
                        model = %model,
                        tokens = total,
                        cost_micros,
                        "recorded key usage"
                    );
                    state
                        .key_usage
                        .record_usage(key_id, total, cost_micros, chrono::Utc::now());
                }
                Response::from_parts(resp_parts, Body::from(resp_bytes))
            }
            Err(_) => Response::from_parts(resp_parts, Body::empty()),
        }
    } else {
        response
    };

    match state
        .rate_limiter
        .read()
        .await
        .check_rate_limit(&provider)
        .await
    {
        Ok(()) => response,
        Err(err) => {
            tracing::warn!("Rate limit exceeded for provider '{}': {}", provider, err);
            state.event_bus.publish(GatewayEvent::RateLimitExceeded {
                request_id: rid,
                provider: provider.clone(),
                retry_after_secs: 60,
            });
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::tests::{body_json, make_state, test_config};
    use axum::Json;
    use axum::Router;
    use axum::http::header;
    use axum::routing::post;
    use gateway_config::schema::BudgetLimits;
    use tower::ServiceExt;

    /// Stub chat handler returning a fixed JSON body with usage.
    async fn chat_json_handler() -> Json<serde_json::Value> {
        Json(serde_json::json!({
            "id": "resp-1",
            "model": "gpt-4",
            "provider": "openai",
            "usage": { "prompt_tokens": 5, "completion_tokens": 5, "total_tokens": 10 }
        }))
    }

    fn app(state: Arc<AppState>) -> Router {
        Router::new()
            .route("/v1/chat/completions", post(chat_json_handler))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                rate_limit,
            ))
            .layer(Extension(state))
    }

    fn chat_request(stream: bool) -> Request {
        let mut req = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "model": "gpt-4", "messages": [], "stream": stream }).to_string(),
            ))
            .unwrap();
        req.extensions_mut().insert(ValidatedApiKey {
            key_id: "k1".to_string(),
            label: "test".to_string(),
        });
        req
    }

    #[tokio::test]
    async fn tpm_exceeded_returns_429_with_retry_after() {
        let config = test_config();
        let state = make_state(&config).await;
        state.key_usage.set_key_limits("k1", Some(1), None);
        state.key_usage.record_usage("k1", 2, 0, chrono::Utc::now());

        let resp = app(state.clone())
            .oneshot(chat_request(false))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
        let retry_after = resp
            .headers()
            .get(header::RETRY_AFTER)
            .expect("Retry-After header")
            .to_str()
            .unwrap();
        assert_eq!(retry_after, "60");
        let v = body_json(resp).await;
        assert_eq!(v["error"]["type"], "rate_limit_exceeded");
    }

    #[tokio::test]
    async fn budget_exceeded_returns_429_budget_type() {
        let config = test_config();
        let state = make_state(&config).await;
        state.key_usage.set_key_limits(
            "k1",
            None,
            Some(BudgetLimits {
                max_cost_micros: Some(1),
                max_tokens: None,
                max_requests: None,
            }),
        );
        state
            .key_usage
            .record_usage("k1", 0, 100, chrono::Utc::now());

        let resp = app(state.clone())
            .oneshot(chat_request(false))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
        let retry_after = resp
            .headers()
            .get(header::RETRY_AFTER)
            .expect("Retry-After header")
            .to_str()
            .unwrap();
        assert_eq!(retry_after, "60");
        let v = body_json(resp).await;
        assert_eq!(v["error"]["type"], "budget_exceeded");
    }

    #[tokio::test]
    async fn no_limits_passes_and_records_usage() {
        let config = test_config();
        let state = make_state(&config).await;

        let resp = app(state.clone())
            .oneshot(chat_request(false))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let v = body_json(resp).await;
        assert_eq!(v["usage"]["prompt_tokens"], 5);

        let period = state.key_usage.period_usage("k1", chrono::Utc::now());
        assert!(
            period.tokens >= 10,
            "expected usage recorded (>=10 tokens), got {:?}",
            period
        );
    }

    #[tokio::test]
    async fn stream_true_skips_recording_and_preserves_body() {
        let config = test_config();
        let state = make_state(&config).await;

        let resp = app(state.clone())
            .oneshot(chat_request(true))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let v = body_json(resp).await;
        assert_eq!(v["usage"]["prompt_tokens"], 5);
        assert_eq!(v["usage"]["completion_tokens"], 5);

        let period = state.key_usage.period_usage("k1", chrono::Utc::now());
        assert_eq!(period.tokens, 0, "streaming must not record usage");
        assert_eq!(period.requests, 0, "streaming must not record usage");
    }
}
