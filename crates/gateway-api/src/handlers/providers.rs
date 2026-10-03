use axum::Json;
use axum::extract::{Extension, Path};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use std::sync::Arc;

use crate::AppState;

/// GET /v1/providers/health — return health status for all providers (admin only).
pub async fn providers_health(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    // Auth is enforced by the auth middleware layer on protected routes.
    // This endpoint is registered under /v1/ which requires auth.
    let providers: Vec<serde_json::Value> = state
        .readiness_targets
        .read()
        .expect("readiness_targets lock poisoned")
        .iter()
        .map(|(name, base_url, _)| {
            serde_json::json!({
                "name": name,
                "base_url": base_url,
                "status": "unknown",
                "last_check": null,
                "latency_ms": null
            })
        })
        .collect();

    Json(serde_json::json!({ "providers": providers }))
}

/// POST /v1/providers/:name/health — trigger a health check for one provider.
pub async fn provider_health_check(
    Extension(state): Extension<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    // Find the provider (clone out of the lock — health check awaits below).
    let provider = state
        .readiness_targets
        .read()
        .expect("readiness_targets lock poisoned")
        .iter()
        .find(|(n, _, _)| n == &name)
        .cloned();
    match provider {
        Some((name, base_url, api_key)) => {
            let url = format!("{}/models", base_url.trim_end_matches('/'));
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap_or_default();
            let start = std::time::Instant::now();
            let result = client
                .get(&url)
                .header("Authorization", format!("Bearer {}", api_key))
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await;
            let latency = start.elapsed().as_millis() as u64;

            let status = match result {
                Ok(resp) if resp.status().is_success() => "healthy",
                Ok(resp) if resp.status().is_server_error() => "unhealthy",
                Ok(_) => "degraded",
                Err(_) => "unhealthy",
            };

            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "name": name,
                    "status": status,
                    "latency_ms": latency
                })),
            )
                .into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": format!("Provider '{}' not found", name) })),
        )
            .into_response(),
    }
}
