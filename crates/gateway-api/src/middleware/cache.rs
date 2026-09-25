use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::{self, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

use gateway_core::types::ChatRequest;
use gateway_events::types::GatewayEvent;

use super::RequestId;
use crate::AppState;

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

    let rid = request
        .extensions()
        .get::<RequestId>()
        .map(|r| r.0.clone())
        .unwrap_or_default();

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
            let mut request = Request::from_parts(parts, Body::from(body_bytes));
            request.extensions_mut().insert(RequestId(rid));
            return next.run(request).await;
        }
    };

    // Streaming responses are never cached.
    let store_in_cache = !chat_request.stream;

    // Check cache for hit.
    if let Some(cached) = state.cache.get(&chat_request).await {
        tracing::debug!("Cache hit for model={}", chat_request.model);
        state.event_bus.publish(GatewayEvent::CacheHit {
            request_id: rid,
            key: chat_request.model.clone(),
        });
        return Response::builder()
            .status(StatusCode::OK)
            .header(http::header::CONTENT_TYPE, "application/json")
            .body(Body::from(cached))
            .unwrap();
    }

    // Cache miss — forward to handler.
    state.event_bus.publish(GatewayEvent::CacheMiss {
        request_id: rid.clone(),
        key: chat_request.model.clone(),
    });
    let mut request = Request::from_parts(parts, Body::from(body_bytes));
    request.extensions_mut().insert(RequestId(rid));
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
