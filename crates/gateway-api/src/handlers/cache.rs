use axum::extract::Extension;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;

use crate::AppState;

/// GET /v1/cache/stats — return cache statistics.
pub async fn cache_stats(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    let stats = state.cache.stats();
    Json(serde_json::json!({
        "enabled": stats.enabled,
        "entry_count": stats.entry_count,
        "weighted_size": stats.weighted_size,
    }))
}

/// DELETE /v1/cache — clear all cached entries.
pub async fn cache_clear(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    state.cache.clear().await;
    (
        StatusCode::OK,
        Json(serde_json::json!({ "message": "Cache cleared" })),
    )
}
