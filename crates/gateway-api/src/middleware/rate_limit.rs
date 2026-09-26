use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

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
    let router_guard = state.router.read().await;
    let provider = serde_json::from_slice::<ChatRequest>(&bytes)
        .ok()
        .and_then(|chat| {
            router_guard
                .resolve_provider(&chat)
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
