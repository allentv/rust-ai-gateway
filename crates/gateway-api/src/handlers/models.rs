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
    let models = state.router.read().await.available_models_with_providers();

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

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::Request;
    use tower::ServiceExt;

    use crate::handlers::tests::{body_json, make_state, test_config};

    #[tokio::test]
    async fn test_list_models_returns_configured_providers() {
        let config = test_config();
        let state = make_state(&config).await;
        let app = Router::new()
            .route("/v1/models", axum::routing::get(list_models))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        assert_eq!(resp.status(), 200);
        let body = body_json(resp).await;
        let data = body.get("data").unwrap().as_array().unwrap();
        assert!(!data.is_empty());
    }

    #[tokio::test]
    async fn test_list_models_response_shape() {
        let config = test_config();
        let state = make_state(&config).await;
        let app = Router::new()
            .route("/v1/models", axum::routing::get(list_models))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;
        assert_eq!(body.get("object").unwrap(), "list");
        let data = body.get("data").unwrap().as_array().unwrap();
        for model in data {
            assert!(model.get("id").is_some());
            assert!(model.get("object").is_some());
            assert_eq!(model.get("object").unwrap(), "model");
            assert!(model.get("owned_by").is_some());
        }
    }

    #[tokio::test]
    async fn test_models_get_only() {
        let config = test_config();
        let state = make_state(&config).await;
        let app = Router::new()
            .route("/v1/models", axum::routing::get(list_models))
            .layer(Extension(state));

        let req = Request::builder()
            .method("POST")
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        assert_eq!(resp.status(), 405);
    }

    #[tokio::test]
    async fn test_list_models_provider_ownership() {
        let config = test_config();
        let state = make_state(&config).await;
        let app = Router::new()
            .route("/v1/models", axum::routing::get(list_models))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;
        let data = body.get("data").unwrap().as_array().unwrap();
        for model in data {
            let owned_by = model.get("owned_by").unwrap().as_str().unwrap();
            assert!(!owned_by.is_empty());
        }
    }

    #[tokio::test]
    async fn test_list_models_with_providers() {
        let config = test_config();
        let state = make_state(&config).await;
        let app = Router::new()
            .route("/v1/models", axum::routing::get(list_models))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;
        let data = body.get("data").unwrap().as_array().unwrap();
        // We configured openai with gpt-4 and gpt-3.5-turbo
        assert!(data.len() >= 2);
    }
}
