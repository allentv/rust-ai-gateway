use axum::body::Body;
use axum::extract::Extension;
use axum::http::Request;
use axum::Router;
use tower::ServiceExt;

use super::{body_json, empty_router_state, state_with_readiness_targets};
use crate::handlers::readiness;

#[tokio::test]
async fn test_readiness_no_targets_returns_ready() {
    let state = empty_router_state().await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 200);
}

#[tokio::test]
async fn test_readiness_response_shape_ready() {
    let state = empty_router_state().await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    let body = body_json(resp).await;
    let obj = body.as_object().unwrap();
    assert!(obj.contains_key("status"));
    assert!(obj.contains_key("providers"));
}

#[tokio::test]
async fn test_readiness_unreachable_provider_returns_503() {
    // Use a non-routable address to simulate unreachable provider
    let targets = vec![(
        "openai".to_string(),
        "http://192.0.2.1:1".to_string(),
        "test-key".to_string(),
    )];
    let state = state_with_readiness_targets(targets).await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 503);
}

#[tokio::test]
async fn test_readiness_response_shape_not_ready() {
    let targets = vec![(
        "openai".to_string(),
        "http://192.0.2.1:1".to_string(),
        "test-key".to_string(),
    )];
    let state = state_with_readiness_targets(targets).await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    let body = body_json(resp).await;
    let obj = body.as_object().unwrap();
    assert!(obj.contains_key("status"));
    assert!(obj.contains_key("unreachable"));
}

#[tokio::test]
async fn test_readiness_get_only() {
    let state = empty_router_state().await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .method("POST")
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 405);
}

#[tokio::test]
async fn test_readiness_empty_api_key() {
    let targets = vec![(
        "openai".to_string(),
        "http://192.0.2.1:1".to_string(),
        String::new(),
    )];
    let state = state_with_readiness_targets(targets).await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    // Should still return 503 since the provider is unreachable
    assert_eq!(resp.status(), 503);
}

#[tokio::test]
async fn test_readiness_multiple_unreachable() {
    let targets = vec![
        (
            "openai".to_string(),
            "http://192.0.2.1:1".to_string(),
            "key1".to_string(),
        ),
        (
            "anthropic".to_string(),
            "http://192.0.2.1:2".to_string(),
            "key2".to_string(),
        ),
    ];
    let state = state_with_readiness_targets(targets).await;
    let app = Router::new()
        .route("/ready", axum::routing::get(readiness::readiness_check))
        .layer(Extension(state));

    let req = Request::builder()
        .uri("/ready")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 503);
    let body = body_json(resp).await;
    let unreachable = body.get("unreachable").unwrap().as_array().unwrap();
    assert_eq!(unreachable.len(), 2);
}
