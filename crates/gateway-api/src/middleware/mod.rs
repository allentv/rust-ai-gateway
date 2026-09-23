mod auth;
mod cache;
mod cost_meter;
mod rate_limit;

pub(crate) use auth::auth;
pub(crate) use cache::cache;
pub(crate) use cost_meter::cost_meter;
pub(crate) use rate_limit::rate_limit;

use axum::extract::{Extension, Request};
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

use gateway_events::types::GatewayEvent;

use crate::AppState;

/// Newtype for passing request_id through axum extensions.
#[derive(Clone)]
pub(crate) struct RequestId(pub String);

/// Event publishing middleware: publishes `ResponseSent` after the handler
/// completes. Runs innermost so it fires closest to the actual response.
pub(crate) async fn event_publish(
    Extension(state): Extension<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let rid = request
        .extensions()
        .get::<RequestId>()
        .map(|r| r.0.clone())
        .unwrap_or_default();

    let response = next.run(request).await;

    state.event_bus.publish(GatewayEvent::ResponseSent {
        request_id: rid,
        status_code: response.status().as_u16(),
    });

    response
}
