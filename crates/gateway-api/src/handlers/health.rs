use axum::Json;
use serde_json::{Value, json};

pub async fn health_check() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "rust-ai-gateway",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
