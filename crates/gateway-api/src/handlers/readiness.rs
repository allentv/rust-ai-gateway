use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::AppState;

/// Readiness probe: check that all configured providers are reachable.
///
/// Returns 200 OK when every provider responds, 503 Service Unavailable
/// otherwise.
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        get,
        path = "/ready",
        responses(
            (status = 200, description = "All providers ready", body = Value),
            (status = 503, description = "One or more providers unreachable", body = Value),
        ),
        tag = "health"
    )
)]
pub async fn readiness_check(Extension(state): Extension<Arc<AppState>>) -> (StatusCode, Json<Value>) {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut ready = Vec::new();
    let mut unreachable = Vec::new();

    for (name, base_url, api_key) in &state.readiness_targets {
        let url = format!("{}/models", base_url.trim_end_matches('/'));
        let mut req = client.get(&url);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }

        match req.send().await {
            Ok(resp) if resp.status().is_success() => ready.push(name.clone()),
            Ok(resp) => {
                tracing::warn!(
                    "Readiness probe for provider '{}' returned status {}",
                    name,
                    resp.status()
                );
                unreachable.push(name.clone());
            }
            Err(e) => {
                tracing::warn!("Readiness probe for provider '{}' failed: {}", name, e);
                unreachable.push(name.clone());
            }
        }
    }

    if unreachable.is_empty() {
        (
            StatusCode::OK,
            Json(json!({
                "status": "ready",
                "providers": ready,
            })),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "not_ready",
                "providers": ready,
                "unreachable": unreachable,
            })),
        )
    }
}
