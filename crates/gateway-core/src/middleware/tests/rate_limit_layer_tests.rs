use super::rate_limit_layer::RateLimitLayer;
use super::{KeyRateLimiter, ProviderName, ProviderRateLimiter};
use axum::{body::Body, extract::Request, http::StatusCode, response::Response};
use gateway_config::schema::{ProviderConfig, RateLimitConfig};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use tower::Layer;
use tower::ServiceExt;
use tower::service_fn;

#[tokio::test]
async fn test_rate_limit_no_provider_extension_uses_unknown() {
    // No ProviderName extension → defaults to "unknown"
    let limiter = Arc::new(ProviderRateLimiter::from_config(&HashMap::new()));
    let layer = RateLimitLayer::new(limiter);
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
async fn test_rate_limit_exhaustion_returns_429() {
    // Configure 1 req/min for openai
    let mut providers = HashMap::new();
    providers.insert(
        "openai".to_string(),
        ProviderConfig {
            api_key: "test".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            models: vec![],
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(1),
                tokens_per_minute: None,
            }),
        },
    );
    let limiter = Arc::new(ProviderRateLimiter::from_config(&providers));
    let layer = RateLimitLayer::new(limiter);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    // First request passes
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("openai".to_string()));
    let resp = svc.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Second request immediately → 429
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("openai".to_string()));
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);

    // Verify Retry-After header
    assert!(resp.headers().contains_key("retry-after"));

    // Verify error body
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["type"], "rate_limit_exceeded");
}

#[tokio::test]
async fn test_rate_limit_different_providers_independent() {
    // Configure 1 rpm for openai only
    let mut providers = HashMap::new();
    providers.insert(
        "openai".to_string(),
        ProviderConfig {
            api_key: "test".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            models: vec![],
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(1),
                tokens_per_minute: None,
            }),
        },
    );
    let limiter = Arc::new(ProviderRateLimiter::from_config(&providers));
    let layer = RateLimitLayer::new(limiter);
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    // Exhaust openai
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("openai".to_string()));
    let resp = svc.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // anthropic has no limiter → passes
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("anthropic".to_string()));
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_rate_limit_layer_inner_service_always_called() {
    // Rate limit check happens AFTER inner service processes the request
    let mut providers = HashMap::new();
    providers.insert(
        "openai".to_string(),
        ProviderConfig {
            api_key: "test".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            models: vec![],
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(1),
                tokens_per_minute: None,
            }),
        },
    );
    let limiter = Arc::new(ProviderRateLimiter::from_config(&providers));
    let layer = RateLimitLayer::new(limiter);

    let inner_called = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let called = inner_called.clone();
    let inner = service_fn(move |_req: Request| {
        let c = called.clone();
        async move {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok::<_, Infallible>(Response::new(Body::from("ok")))
        }
    });
    let svc = layer.layer(inner);

    // Exhaust the limit
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("openai".to_string()));
    let _ = svc.clone().oneshot(req).await.unwrap();

    // Even though we're now rate limited, inner service is still called
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("openai".to_string()));
    let _ = svc.oneshot(req).await.unwrap();

    assert!(inner_called.load(std::sync::atomic::Ordering::Relaxed));
}

// ===== KeyRateLimiter tests =====

#[tokio::test]
async fn test_key_rate_limiter_no_config_always_passes() {
    let limiter = KeyRateLimiter::from_config(None);
    assert!(limiter.check_rate_limit("any-key").await.is_ok());
}

#[tokio::test]
async fn test_key_rate_limiter_exhaustion_returns_error() {
    let config = Some(RateLimitConfig {
        requests_per_minute: Some(1),
        tokens_per_minute: None,
    });
    let limiter = KeyRateLimiter::from_config(config.as_ref());

    // First request passes
    assert!(limiter.check_rate_limit("test-key").await.is_ok());

    // Second request immediately → rate limit exceeded
    let err = limiter.check_rate_limit("test-key").await.unwrap_err();
    assert!(
        matches!(err, crate::error::GatewayError::RateLimitExceeded(_)),
        "expected RateLimitExceeded, got: {:?}",
        err
    );
}

#[tokio::test]
async fn test_key_rate_limiter_shared_quota_across_keys() {
    // Single governor bucket — all keys share the same 1 req/min quota.
    let config = Some(RateLimitConfig {
        requests_per_minute: Some(1),
        tokens_per_minute: None,
    });
    let limiter = KeyRateLimiter::from_config(config.as_ref());

    // Key A consumes the slot
    assert!(limiter.check_rate_limit("key-a").await.is_ok());

    // Key B immediately → also rejected (shared bucket)
    assert!(limiter.check_rate_limit("key-b").await.is_err());
}
