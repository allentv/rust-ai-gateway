use super::ChatCache;
use super::cache_layer::CacheLayer;
use crate::types::{ChatRequest, ChatResponse};
use axum::{
    body::Body,
    extract::Request,
    http::{StatusCode, header::CONTENT_TYPE},
    response::Response,
};
use gateway_config::schema::CacheConfig;
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::Layer;
use tower::ServiceExt;
use tower::service_fn;

fn test_request(model: &str) -> ChatRequest {
    ChatRequest {
        messages: vec![],
        model: model.to_string(),
        max_tokens: None,
        temperature: None,
        stream: false,
        provider: None,
    }
}

fn chat_response_json() -> String {
    serde_json::to_string(&ChatResponse {
        id: "resp-1".to_string(),
        content: "cached-body".to_string(),
        usage: crate::types::TokenUsage::new(10, 20),
        model: "gpt-4".to_string(),
        provider: "openai".to_string(),
        created_at: chrono::Utc::now(),
    })
    .unwrap()
}

#[tokio::test]
async fn test_cache_layer_get_request_passthrough() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );
    let layer = CacheLayer::new(cache);

    let inner_called = Arc::new(AtomicUsize::new(0));
    let called = inner_called.clone();
    let inner = service_fn(move |_req: Request| {
        let c = called.clone();
        async move {
            c.fetch_add(1, Ordering::Relaxed);
            Ok::<_, Infallible>(Response::new(Body::from("get-response")))
        }
    });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("GET")
        .uri("/chat")
        .body(Body::empty())
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(inner_called.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn test_cache_layer_non_json_post_passthrough() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );
    let layer = CacheLayer::new(cache);

    let inner_called = Arc::new(AtomicUsize::new(0));
    let called = inner_called.clone();
    let inner = service_fn(move |_req: Request| {
        let c = called.clone();
        async move {
            c.fetch_add(1, Ordering::Relaxed);
            Ok::<_, Infallible>(Response::new(Body::from("text-response")))
        }
    });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "text/plain")
        .body(Body::from("some text"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(inner_called.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn test_cache_layer_invalid_json_passthrough() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );
    let layer = CacheLayer::new(cache);

    let inner_called = Arc::new(AtomicUsize::new(0));
    let called = inner_called.clone();
    let inner = service_fn(move |_req: Request| {
        let c = called.clone();
        async move {
            c.fetch_add(1, Ordering::Relaxed);
            Ok::<_, Infallible>(Response::new(Body::from("inner-response")))
        }
    });
    let svc = layer.layer(inner);

    // POST with JSON content type but invalid ChatRequest body
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from("not-valid-json"))
        .unwrap();

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(inner_called.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn test_cache_layer_streaming_not_cached() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );
    let layer = CacheLayer::new(cache.clone());

    let inner = service_fn(|_req: Request| async {
        let resp_body = chat_response_json();
        Ok::<_, Infallible>(Response::new(Body::from(resp_body)))
    });
    let svc = layer.layer(inner);

    // Streaming request
    let request = ChatRequest {
        messages: vec![],
        model: "gpt-4".to_string(),
        max_tokens: None,
        temperature: None,
        stream: true,
        provider: None,
    };

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Streaming responses are not cached
    assert!(cache.get(&request).await.is_none());
}

#[tokio::test]
async fn test_cache_layer_error_response_not_cached() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );
    let layer = CacheLayer::new(cache.clone());

    let inner = service_fn(|_req: Request| async {
        Ok::<_, Infallible>(
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::from("error"))
                .unwrap(),
        )
    });
    let svc = layer.layer(inner);

    let request = test_request("gpt-4");
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);

    // Error responses are not cached
    assert!(cache.get(&request).await.is_none());
}

#[tokio::test]
async fn test_cache_layer_disabled_passthrough() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: false,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );

    let inner_calls = Arc::new(AtomicUsize::new(0));
    let called = inner_calls.clone();
    let inner = service_fn(move |_req: Request| {
        let c = called.clone();
        async move {
            c.fetch_add(1, Ordering::Relaxed);
            let resp_body = chat_response_json();
            Ok::<_, Infallible>(Response::new(Body::from(resp_body)))
        }
    });

    let layer = CacheLayer::new(cache);
    let svc = layer.layer(inner);

    let request = test_request("gpt-4");

    // First request → inner called
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let _ = svc.clone().oneshot(req).await.unwrap();
    assert_eq!(inner_calls.load(Ordering::Relaxed), 1);

    // Second identical request → inner called again (cache disabled)
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let _ = svc.oneshot(req).await.unwrap();
    assert_eq!(inner_calls.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn test_cache_layer_caches_valid_response() {
    let cache = Arc::new(
        ChatCache::new(&CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        })
        .await
        .unwrap(),
    );
    let layer = CacheLayer::new(cache.clone());

    let inner_calls = Arc::new(AtomicUsize::new(0));
    let called = inner_calls.clone();
    let inner = service_fn(move |_req: Request| {
        let c = called.clone();
        async move {
            c.fetch_add(1, Ordering::Relaxed);
            let resp_body = chat_response_json();
            Ok::<_, Infallible>(Response::new(Body::from(resp_body)))
        }
    });
    let svc = layer.layer(inner);

    let request = test_request("gpt-4");

    // First request → cache miss, inner called
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(inner_calls.load(Ordering::Relaxed), 1);

    // Verify cache is populated
    assert!(cache.get(&request).await.is_some());

    // Second identical request → cache hit, inner NOT called
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(inner_calls.load(Ordering::Relaxed), 1);

    // Verify response body is from cache
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&body).contains("cached-body"));
}
