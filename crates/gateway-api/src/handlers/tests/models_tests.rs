use axum::body::Body;
use axum::extract::Extension;
use axum::http::Request;
use axum::Router;
use tower::ServiceExt;

use super::{body_json, make_state, test_config};
use crate::handlers::models;

#[tokio::test]
async fn test_list_models_returns_configured_providers() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route("/v1/models", axum::routing::get(models::list_models))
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
        .route("/v1/models", axum::routing::get(models::list_models))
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
        .route("/v1/models", axum::routing::get(models::list_models))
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
        .route("/v1/models", axum::routing::get(models::list_models))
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
        .route("/v1/models", axum::routing::get(models::list_models))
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
