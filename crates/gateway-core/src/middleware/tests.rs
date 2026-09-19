use super::auth_layer::AuthLayer;
use super::cache_layer::CacheLayer;
use super::cost_meter_layer::CostMeterLayer;
use super::rate_limit_layer::RateLimitLayer;
use super::*;
use axum::{
    body::Body,
    extract::Request,
    http::{header, StatusCode},
    response::Response,
};
use gateway_config::schema::{CacheConfig, MeteringConfig, MetricType, ProviderConfig, RateLimitConfig};
use std::convert::Infallible;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use tower::service_fn;
use tower::Layer;
use tower::ServiceExt;

#[tokio::test]
async fn test_rate_limiter_creation() {
    let mut providers = HashMap::new();
    providers.insert(
        "openai".to_string(),
        ProviderConfig {
            api_key: "test".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            models: vec![],
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(60),
                tokens_per_minute: None,
            }),
        },
    );

    let limiter = ProviderRateLimiter::from_config(&providers);
    assert!(limiter.check_rate_limit("openai").await.is_ok());
    assert!(limiter.check_rate_limit("unknown").await.is_ok());
}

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

fn test_response() -> ChatResponse {
    ChatResponse {
        id: "test".to_string(),
        content: "hello".to_string(),
        usage: TokenUsage::new(10, 20),
        model: "gpt-4".to_string(),
        provider: "openai".to_string(),
        created_at: chrono::Utc::now(),
    }
}

#[tokio::test]
async fn test_cache_operations() {
    let config = CacheConfig {
        enabled: true,
        ttl_seconds: 60,
        max_size: 100,
        ..Default::default()
    };
    let cache = ChatCache::new(&config).await.unwrap();

    let request = test_request("gpt-4");

    // Cache miss
    assert!(cache.get(&request).await.is_none());

    let response = test_response();

    cache.put(&request, &response).await;

    // Cache hit returns the stored JSON bytes
    let cached = cache.get(&request).await;
    assert!(cached.is_some());
    let bytes = cached.unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("hello"));
    let parsed: ChatResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed.content, "hello");
    assert_eq!(parsed.usage.total_tokens, 30);
}

#[tokio::test]
async fn test_cache_disabled() {
    let config = CacheConfig {
        enabled: false,
        ttl_seconds: 60,
        max_size: 100,
        ..Default::default()
    };
    let cache = ChatCache::new(&config).await.unwrap();

    let request = test_request("gpt-4");
    let response = test_response();

    // Disabled cache never serves entries and put is a no-op
    assert!(cache.get(&request).await.is_none());
    cache.put(&request, &response).await;
    assert!(cache.get(&request).await.is_none());
    assert_eq!(cache.stats().entry_count, 0);
}

#[tokio::test]
async fn test_cache_key_uniqueness() {
    let config = CacheConfig {
        enabled: true,
        ttl_seconds: 60,
        max_size: 100,
        ..Default::default()
    };
    let cache = ChatCache::new(&config).await.unwrap();

    let request = |temperature: Option<f32>, max_tokens: Option<u32>| ChatRequest {
        messages: vec![],
        model: "gpt-4".to_string(),
        max_tokens,
        temperature,
        stream: false,
        provider: None,
    };

    let req_a = request(Some(0.5), Some(100));
    let req_b = request(Some(0.7), Some(100));
    let req_c = request(Some(0.5), Some(200));

    cache.put(&req_a, &test_response()).await;

    // Different temperature/max_tokens produce different cache keys
    assert!(cache.get(&req_a).await.is_some());
    assert!(cache.get(&req_b).await.is_none());
    assert!(cache.get(&req_c).await.is_none());

    // Identical requests share a cache key
    let req_dup = request(Some(0.5), Some(100));
    assert!(cache.get(&req_dup).await.is_some());
}

#[tokio::test]
async fn test_cache_clear() {
    let config = CacheConfig {
        enabled: true,
        ttl_seconds: 60,
        max_size: 100,
        ..Default::default()
    };
    let cache = ChatCache::new(&config).await.unwrap();

    let request = test_request("gpt-4");
    cache.put(&request, &test_response()).await;
    assert!(cache.get(&request).await.is_some());

    cache.clear().await;

    // Cleared cache misses
    assert!(cache.get(&request).await.is_none());
}

#[test]
fn test_auth_validator() {
    let validator = AuthValidator::new(vec!["key1".to_string()], true);

    // Valid key
    assert!(validator.validate_api_key(Some("key1")).is_ok());

    // Invalid key
    assert!(validator.validate_api_key(Some("wrong")).is_err());

    // Missing key when required
    assert!(validator.validate_api_key(None).is_err());

    // Missing key when not required
    let validator2 = AuthValidator::new(vec![], false);
    assert!(validator2.validate_api_key(None).is_ok());
}

#[tokio::test]
async fn test_cost_meter() {
    let config = MeteringConfig {
        enabled: true,
        metrics: vec![
            MetricType::RequestCount,
            MetricType::TokenUsage,
            MetricType::CostEstimate,
        ],
    };
    let meter = CostMeter::new(&config);

    let usage = TokenUsage::new(100, 50);
    meter.record_request("openai", &usage).await;
    meter.record_estimated_cost(1_000_000).await;

    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 1);
    assert_eq!(stats.total_prompt_tokens, 100);
    assert_eq!(stats.total_completion_tokens, 50);
    assert_eq!(stats.total_tokens, 150);
    assert_eq!(stats.provider_requests.get("openai"), Some(&1));
    assert_eq!(stats.provider_tokens.get("openai"), Some(&150));
    assert_eq!(stats.estimated_cost, 1_000_000);
}

// ===== Layer tests =====

#[tokio::test]
async fn test_auth_layer_rejects_missing_key() {
    let validator = Arc::new(AuthValidator::new(vec!["secret".to_string()], true));
    let layer = AuthLayer::new(validator);

    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    // Missing key -> 401
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let resp = svc.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Correct key -> forwarded handler returns 200
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .header(header::AUTHORIZATION, "secret")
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
async fn test_rate_limit_layer_passthrough() {
    // No providers configured -> no limiters -> any request passes
    let limiter = Arc::new(ProviderRateLimiter::from_config(&HashMap::new()));
    let layer = RateLimitLayer::new(limiter);

    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    req.extensions_mut()
        .insert(ProviderName("openai".to_string()));

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&body[..], b"ok");
}

#[tokio::test]
async fn test_cache_layer_hit() {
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

    // Prime the cache
    let request = test_request("gpt-4");
    let mut response = test_response();
    response.content = "cached-content".to_string();
    cache.put(&request, &response).await;

    // Counting inner service: must NOT be called on a cache hit
    let inner_calls = Arc::new(AtomicUsize::new(0));
    let inner_calls_clone = inner_calls.clone();
    let inner = service_fn(move |_req: Request| {
        let calls = inner_calls_clone.clone();
        async move {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<_, Infallible>(Response::new(Body::from("uncached")))
        }
    });

    let layer = CacheLayer::new(cache);
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(inner_calls.load(Ordering::Relaxed), 0);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&body).contains("cached-content"));
}

#[tokio::test]
async fn test_cache_layer_miss_forwards() {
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

    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("fresh"))) });
    let svc = layer.layer(inner);

    let request = test_request("gpt-4");
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&body[..], b"fresh");
}

#[tokio::test]
async fn test_cost_meter_layer() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: true,
        metrics: vec![
            MetricType::RequestCount,
            MetricType::TokenUsage,
            MetricType::CostEstimate,
        ],
    }));
    let response = test_response();
    let inner = service_fn(move |_req: Request| {
        let bytes = serde_json::to_vec(&response).unwrap();
        async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
    });

    let layer = CostMeterLayer::new(meter.clone());
    let svc = layer.layer(inner);

    let request = test_request("gpt-4");
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 1);
    assert_eq!(stats.provider_requests.get("openai"), Some(&1));
    assert_eq!(stats.provider_tokens.get("openai"), Some(&30));
    assert!(stats.estimated_cost > 0);
}

// Sub-modules for test organization
mod auth_layer_tests;
mod cache_layer_tests;
mod cost_meter_layer_tests;
mod rate_limit_layer_tests;
