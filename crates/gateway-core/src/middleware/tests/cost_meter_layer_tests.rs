use super::cost_meter_layer::CostMeterLayer;
use super::{CostMeter, ProviderName};
use crate::types::{ChatRequest, ChatResponse};
use axum::{
    body::Body,
    extract::Request,
    http::{header::CONTENT_TYPE, StatusCode},
    response::Response,
};
use gateway_config::schema::{MeteringConfig, MetricType};
use std::convert::Infallible;
use std::sync::Arc;
use tower::service_fn;
use tower::Layer;
use tower::ServiceExt;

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
        usage: crate::types::TokenUsage::new(10, 20),
        model: "gpt-4".to_string(),
        provider: "openai".to_string(),
        created_at: chrono::Utc::now(),
    }
}

#[tokio::test]
async fn test_cost_meter_layer_get_passthrough() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: true,
        metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
    }));
    let layer = CostMeterLayer::new(meter.clone());
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("GET")
        .uri("/chat")
        .body(Body::empty())
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // GET requests are not metered
    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 0);
}

#[tokio::test]
async fn test_cost_meter_layer_non_json_post_passthrough() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: true,
        metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
    }));
    let layer = CostMeterLayer::new(meter.clone());
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "text/plain")
        .body(Body::from("some text"))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Non-JSON POST requests are not metered
    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 0);
}

#[tokio::test]
async fn test_cost_meter_layer_invalid_json_passthrough() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: true,
        metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
    }));
    let layer = CostMeterLayer::new(meter.clone());
    let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
    let svc = layer.layer(inner);

    // JSON content type but invalid ChatRequest body
    let req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from("not-valid-chat-request"))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Invalid JSON → not metered
    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 0);
}

#[tokio::test]
async fn test_cost_meter_layer_uses_extension_provider() {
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
    let mut req = Request::builder()
        .method("POST")
        .uri("/chat")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    // ProviderName extension overrides response.provider
    req.extensions_mut()
        .insert(ProviderName("anthropic".to_string()));

    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 1);
    // Tracked under extension provider, not response provider
    assert_eq!(stats.provider_requests.get("anthropic"), Some(&1));
    assert_eq!(stats.provider_requests.get("openai"), None);
    assert!(stats.estimated_cost > 0);
}

#[tokio::test]
async fn test_cost_meter_layer_multiple_requests() {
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

    // Two requests
    for _ in 0..2 {
        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&request).unwrap()))
            .unwrap();
        let resp = svc.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 2);
    assert_eq!(stats.provider_requests.get("openai"), Some(&2));
    assert_eq!(stats.provider_tokens.get("openai"), Some(&60));
    assert!(stats.estimated_cost > 0);
}

#[tokio::test]
async fn test_cost_meter_layer_disabled_no_recording() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: false,
        metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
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
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Disabled meter → no stats recorded
    let stats = meter.stats().await;
    assert_eq!(stats.total_requests, 0);
    assert_eq!(stats.total_tokens, 0);
    assert_eq!(stats.estimated_cost, 0);
}

#[tokio::test]
async fn test_cost_meter_layer_usage_headers_present_when_enabled() {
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
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Verify usage headers are present
    let headers = resp.headers();
    assert!(headers.get("x-tributary-usage-input-tokens").is_some());
    assert!(headers.get("x-tributary-usage-output-tokens").is_some());
    assert!(headers.get("x-tributary-usage-total-tokens").is_some());
    assert!(headers.get("x-tributary-cost-micros").is_some());

    // Verify header values match test_response usage (10 prompt, 20 completion, 30 total)
    assert_eq!(
        headers
            .get("x-tributary-usage-input-tokens")
            .unwrap()
            .to_str()
            .unwrap(),
        "10"
    );
    assert_eq!(
        headers
            .get("x-tributary-usage-output-tokens")
            .unwrap()
            .to_str()
            .unwrap(),
        "20"
    );
    assert_eq!(
        headers
            .get("x-tributary-usage-total-tokens")
            .unwrap()
            .to_str()
            .unwrap(),
        "30"
    );
}

#[tokio::test]
async fn test_cost_meter_layer_headers_absent_when_disabled() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: false,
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
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Verify usage headers are absent when metering disabled
    let headers = resp.headers();
    assert!(headers.get("x-tributary-usage-input-tokens").is_none());
    assert!(headers.get("x-tributary-usage-output-tokens").is_none());
    assert!(headers.get("x-tributary-usage-total-tokens").is_none());
    assert!(headers.get("x-tributary-cost-micros").is_none());
}

#[tokio::test]
async fn test_cost_meter_layer_cost_header_absent_without_cost_estimate_metric() {
    let meter = Arc::new(CostMeter::new(&MeteringConfig {
        enabled: true,
        metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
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
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&request).unwrap()))
        .unwrap();
    let resp = svc.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Usage headers present, but cost header absent (no CostEstimate metric)
    let headers = resp.headers();
    assert!(headers.get("x-tributary-usage-input-tokens").is_some());
    assert!(headers.get("x-tributary-cost-micros").is_none());
}
