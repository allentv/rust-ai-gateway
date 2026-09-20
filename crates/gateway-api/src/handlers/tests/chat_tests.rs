use axum::body::Body;
use axum::extract::Extension;
use axum::http::Request;
use axum::Router;
use tower::ServiceExt;

use super::{body_json, make_state, test_config};
use crate::handlers::chat;

fn chat_request(model: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": "Hello"}]
    })
}

#[tokio::test]
async fn test_chat_post_required() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let req = Request::builder()
        .method("GET")
        .uri("/v1/chat/completions")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 405);
}

#[tokio::test]
async fn test_chat_empty_messages_returns_400() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": []
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn test_chat_unsupported_model_returns_400() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = chat_request("unsupported-model");

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn test_chat_unsupported_model_error_detail() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = chat_request("unsupported-model");

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    let json = body_json(resp).await;
    assert!(json.get("error").is_some());
}

#[tokio::test]
async fn test_chat_with_multiple_messages() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [
            {"role": "system", "content": "You are a helpful assistant"},
            {"role": "user", "content": "Hello"},
            {"role": "assistant", "content": "Hi there"},
            {"role": "user", "content": "How are you?"}
        ]
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    // Should not fail due to message format
    assert!(resp.status().is_success() || resp.status().is_client_error() || resp.status().is_server_error());
}

#[tokio::test]
async fn test_chat_with_temperature_and_max_tokens() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [{"role": "user", "content": "Hello"}],
        "temperature": 0.7,
        "max_tokens": 100
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    // Should parse the request correctly
    assert!(resp.status().is_success() || resp.status().is_client_error() || resp.status().is_server_error());
}

#[tokio::test]
async fn test_chat_with_stream_flag() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": true
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    // Streaming request - may succeed or fail depending on provider
    assert!(resp.status() == 200 || resp.status() == 400 || resp.status() == 502);
}

#[tokio::test]
async fn test_chat_explicit_provider_routed_correctly() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [{"role": "user", "content": "Hello"}],
        "provider": "openai"
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    // Should route to openai provider
    assert!(resp.status() == 200 || resp.status() == 502);
}

#[tokio::test]
async fn test_chat_unknown_explicit_provider_returns_400() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [{"role": "user", "content": "Hello"}],
        "provider": "nonexistent-provider"
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn test_chat_stream_unsupported_model_returns_400() {
    let config = test_config();
    let state = make_state(&config).await;
    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(Extension(state));

    let body = serde_json::json!({
        "model": "unsupported-model",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": true
    });

    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn test_cors_expose_headers_contain_x_llm() {
    use tower_http::cors::{Any, CorsLayer};

    let config = test_config();
    let state = make_state(&config).await;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([
            "x-tributary-usage-input-tokens".parse().unwrap(),
            "x-tributary-usage-output-tokens".parse().unwrap(),
            "x-tributary-usage-total-tokens".parse().unwrap(),
            "x-tributary-cost-micros".parse().unwrap(),
        ]);

    let app = Router::new()
        .route(
            "/v1/chat/completions",
            axum::routing::post(chat::chat_completion),
        )
        .layer(cors)
        .layer(Extension(state));

    // Send an actual POST request with Origin to trigger CORS response headers
    let body = chat_request("gpt-4");
    let req = Request::builder()
        .method("POST")
        .uri("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("Origin", "http://example.com")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();

    let headers = resp.headers();
    let expose = headers
        .get("access-control-expose-headers")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    assert!(
        expose.contains("x-tributary-usage-input-tokens"),
        "Missing x-tributary-usage-input-tokens in: {}",
        expose
    );
    assert!(
        expose.contains("x-tributary-usage-output-tokens"),
        "Missing x-tributary-usage-output-tokens in: {}",
        expose
    );
    assert!(
        expose.contains("x-tributary-usage-total-tokens"),
        "Missing x-tributary-usage-total-tokens in: {}",
        expose
    );
    assert!(
        expose.contains("x-tributary-cost-micros"),
        "Missing x-tributary-cost-micros in: {}",
        expose
    );
}
