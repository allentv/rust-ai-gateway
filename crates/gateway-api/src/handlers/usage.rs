use axum::Json;
use axum::extract::Extension;
use std::sync::Arc;

use crate::AppState;

/// GET /v1/usage/stats — return aggregated usage telemetry.
pub async fn usage_stats(Extension(state): Extension<Arc<AppState>>) -> Json<serde_json::Value> {
    let stats = state.usage_telemetry.stats().await;
    Json(serde_json::to_value(stats).expect("UsageStats is serializable"))
}
