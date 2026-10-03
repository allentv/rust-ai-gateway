use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::AppState;

/// Readiness probe: check that all configured providers are reachable.
///
/// Returns 200 OK when every provider responds, 503 Service Unavailable
/// otherwise.
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        get,
        path = "/ready",
        responses(
            (status = 200, description = "All providers ready", body = Value),
            (status = 503, description = "One or more providers unreachable", body = Value),
        ),
        tag = "health"
    )
)]
pub async fn readiness_check(Extension(state): Extension<Arc<AppState>>) -> (StatusCode, Json<Value>) {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut ready = Vec::new();
    let mut unreachable = Vec::new();

    // Clone targets out of the lock — probes await inside the loop.
    let targets = state
        .readiness_targets
        .read()
        .expect("readiness_targets lock poisoned")
        .clone();
    for (name, base_url, api_key) in &targets {
        let url = format!("{}/models", base_url.trim_end_matches('/'));
        let mut req = client.get(&url);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }

        match req.send().await {
            Ok(resp) if resp.status().is_success() => ready.push(name.clone()),
            Ok(resp) => {
                tracing::warn!(
                    "Readiness probe for provider '{}' returned status {}",
                    name,
                    resp.status()
                );
                unreachable.push(name.clone());
            }
            Err(e) => {
                tracing::warn!("Readiness probe for provider '{}' failed: {}", name, e);
                unreachable.push(name.clone());
            }
        }
    }

    if unreachable.is_empty() {
        (
            StatusCode::OK,
            Json(json!({
                "status": "ready",
                "providers": ready,
            })),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "not_ready",
                "providers": ready,
                "unreachable": unreachable,
            })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::Request;
    use tower::ServiceExt;

    use crate::handlers::tests::{body_json, empty_router_state, state_with_readiness_targets};

    #[tokio::test]
    async fn test_readiness_no_targets_returns_ready() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/ready", axum::routing::get(readiness_check))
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
            .route("/ready", axum::routing::get(readiness_check))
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
            .route("/ready", axum::routing::get(readiness_check))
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
            .route("/ready", axum::routing::get(readiness_check))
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
            .route("/ready", axum::routing::get(readiness_check))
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
            .route("/ready", axum::routing::get(readiness_check))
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
            .route("/ready", axum::routing::get(readiness_check))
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
}
