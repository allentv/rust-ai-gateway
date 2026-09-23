use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use std::sync::Arc;

use crate::AppState;

/// GET /v1/cache/stats — return cache statistics.
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        get,
        path = "/v1/cache/stats",
        responses(
            (status = 200, description = "Cache statistics", body = Value),
        ),
        tag = "cache"
    )
)]
pub async fn cache_stats(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    let stats = state.cache.stats();
    Json(serde_json::json!({
        "enabled": stats.enabled,
        "entry_count": stats.entry_count,
        "weighted_size": stats.weighted_size,
    }))
}

/// DELETE /v1/cache — clear all cached entries.
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        delete,
        path = "/v1/cache",
        responses(
            (status = 200, description = "Cache cleared", body = Value),
        ),
        tag = "cache"
    )
)]
pub async fn cache_clear(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    state.cache.clear().await;
    (
        StatusCode::OK,
        Json(serde_json::json!({ "message": "Cache cleared" })),
    )
}
