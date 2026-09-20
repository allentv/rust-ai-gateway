use super::AuthValidator;
use super::auth_layer::AuthLayer;
use axum::{
    body::Body,
    extract::Request,
    http::{StatusCode, header},
    response::Response,
};
use std::convert::Infallible;
use std::sync::Arc;
use tower::Layer;
use tower::ServiceExt;
use tower::service_fn;

#[tokio::test]
async fn test_auth_layer_wrong_key_rejects() {
    let validator = Arc::new(AuthValidator::new(vec!["secret".to_string()], true));
    let layer = AuthLayer::new(validator);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .header(header::AUTHORIZATION, "wrong-key")
        .body(Body::from("{}"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Verify error response body
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["type"], "authentication_error");
}

#[tokio::test]
async fn test_auth_layer_not_required_passes_without_key() {
    let validator = Arc::new(AuthValidator::new(vec!["secret".to_string()], false));
    let layer = AuthLayer::new(validator);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_auth_layer_empty_keys_required_rejects_missing() {
    // No keys configured, but auth required → missing key is rejected
    let validator = Arc::new(AuthValidator::new(vec![], true));
    let layer = AuthLayer::new(validator);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_auth_layer_empty_keys_required_accepts_any_key() {
    // No keys configured, auth required → any key passes (api_keys.is_empty() branch)
    let validator = Arc::new(AuthValidator::new(vec![], true));
    let layer = AuthLayer::new(validator);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .header(header::AUTHORIZATION, "any-key-at-all")
        .body(Body::from("{}"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&body[..], b"ok");
}

#[tokio::test]
async fn test_auth_layer_multiple_keys_only_matching_passes() {
    let validator = Arc::new(AuthValidator::new(
        vec!["key-a".to_string(), "key-b".to_string()],
        true,
    ));
    let layer = AuthLayer::new(validator);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    // key-a passes
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(header::AUTHORIZATION, "key-a")
        .body(Body::from("{}"))
        .unwrap();
    let resp = svc.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // key-c (not configured) is rejected
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(header::AUTHORIZATION, "key-c")
        .body(Body::from("{}"))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_auth_layer_response_body_contains_error_type() {
    let validator = Arc::new(AuthValidator::new(vec!["real-key".to_string()], true));
    let layer = AuthLayer::new(validator);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(header::AUTHORIZATION, "bad-key")
        .body(Body::from("{}"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(
        json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Invalid API key")
    );
}
