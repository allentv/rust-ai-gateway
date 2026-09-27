use std::sync::Arc;

use crate::governance::opa::OpaEngine;
use crate::governance::{PolicyDecision, PolicyEngine, PolicyInput};
use gateway_config::schema::FallbackStrategy;

fn make_input() -> PolicyInput {
    PolicyInput {
        method: "POST".to_string(),
        path: "/v1/chat/completions".to_string(),
        model: Some("gpt-4".to_string()),
        provider: Some("openai".to_string()),
        messages: None,
        headers: std::collections::HashMap::new(),
        user_id: Some("user-1".to_string()),
        team: Some("engineering".to_string()),
        virtual_key: Some("key-123".to_string()),
        metadata: None,
        estimated_cost: Some(0.05),
        token_count: Some(150),
        region: Some("us-east-1".to_string()),
        timestamp: "2026-09-27T10:00:00Z".to_string(),
    }
}

/// Start a mock OPA server that responds with the given JSON body.
async fn start_mock_opa(body: serde_json::Value) -> String {
    let app = axum::Router::new().route(
        "/v1/data/gateway/auth/allow",
        axum::routing::post(move || {
            let body = body.clone();
            async move { axum::Json(body) }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

/// Start a mock OPA server that delays responses (for timeout testing).
async fn start_slow_mock_opa(delay_ms: u64) -> String {
    let app = axum::Router::new().route(
        "/v1/data/gateway/auth/allow",
        axum::routing::post(move || async move {
            tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            axum::Json(serde_json::json!({"result": true}))
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn integration_opa_allow() {
    let endpoint = start_mock_opa(serde_json::json!({"result": true})).await;
    let engine = OpaEngine::new(
        endpoint,
        5000,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Deny,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_allow());
}

#[tokio::test]
async fn integration_opa_deny() {
    let endpoint = start_mock_opa(serde_json::json!({"result": false})).await;
    let engine = OpaEngine::new(
        endpoint,
        5000,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Deny,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_deny());
}

#[tokio::test]
async fn integration_opa_timeout_fallback_deny() {
    // Server delays 2s, client timeout 100ms → timeout → fallback deny
    let endpoint = start_slow_mock_opa(2000).await;
    let engine = OpaEngine::new(
        endpoint,
        100,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Deny,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_deny());
}

#[tokio::test]
async fn integration_opa_timeout_fallback_allow() {
    let endpoint = start_slow_mock_opa(2000).await;
    let engine = OpaEngine::new(
        endpoint,
        100,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Allow,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_allow());
}

#[tokio::test]
async fn integration_opa_cached_fallback_miss() {
    // Unreachable endpoint → timeout → cached fallback → no cache → deny
    let engine = OpaEngine::new(
        "http://127.0.0.1:19999".to_string(),
        100,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Cached,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_deny());
}

#[tokio::test]
async fn integration_opa_deny_action_shape() {
    let endpoint = start_mock_opa(serde_json::json!({
        "result": {"action": "deny", "reason": "model not approved"}
    }))
    .await;
    let engine = OpaEngine::new(
        endpoint,
        5000,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Deny,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_deny());
}

#[tokio::test]
async fn integration_opa_allow_action_shape() {
    let endpoint = start_mock_opa(serde_json::json!({
        "result": {"action": "allow"}
    }))
    .await;
    let engine = OpaEngine::new(
        endpoint,
        5000,
        "gateway".to_string(),
        "auth/allow".to_string(),
        FallbackStrategy::Deny,
    );

    let input = make_input();
    let decision = engine.evaluate(&input).await.unwrap();
    assert!(decision.is_allow());
}
