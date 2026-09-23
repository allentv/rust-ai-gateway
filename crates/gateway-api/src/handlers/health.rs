use axum::Json;
use serde_json::{Value, json};

/// Health check endpoint — returns service status and version.
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        get,
        path = "/health",
        responses(
            (status = 200, description = "Service is healthy", body = Value),
        ),
        tag = "health"
    )
)]
pub async fn health_check() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "rust-ai-gateway",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
