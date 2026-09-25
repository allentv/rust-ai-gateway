use axum::Json;
use axum::extract::Extension;
use axum::response::IntoResponse;
use std::sync::Arc;

use crate::AppState;

/// GET /v1/errors/stats — return error rate and recent errors.
pub async fn error_stats(Extension(_state): Extension<Arc<AppState>>) -> impl IntoResponse {
    // Stub: in production, query from telemetry/storage
    Json(serde_json::json!({
        "error_rate": 0,
        "by_status": {
            "4xx": 0,
            "5xx": 0
        },
        "recent": []
    }))
}
