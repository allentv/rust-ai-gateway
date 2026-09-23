use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::AppState;

/// List all available models across providers (OpenAI-compatible /v1/models endpoint)
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        get,
        path = "/v1/models",
        responses(
            (status = 200, description = "List of available models", body = Value),
        ),
        tag = "models"
    )
)]
pub async fn list_models(Extension(state): Extension<Arc<AppState>>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let models = state.router.available_models_with_providers();

    let data: Vec<Value> = models
        .iter()
        .map(|(model, provider)| {
            json!({
                "id": model,
                "object": "model",
                "created": 0,
                "owned_by": provider,
            })
        })
        .collect();

    Ok(Json(json!({
        "object": "list",
        "data": data,
    })))
}
