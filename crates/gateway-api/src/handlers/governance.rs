use axum::Json;
use serde_json::{Value, json};

use crate::AppState;

/// OPA governance health check endpoint.
///
/// Returns the connectivity status of the OPA engine.
/// MUST NOT block if OPA is unreachable — returns 200 with `connected: false`.
pub async fn opa_health(
    axum::extract::Extension(state): axum::extract::Extension<std::sync::Arc<AppState>>,
) -> Json<Value> {
    match &state.governance_engine {
        Some(engine) => {
            let connected = engine.is_healthy();
            Json(json!({
                "engine": engine.name(),
                "connected": connected,
            }))
        }
        None => Json(json!({
            "engine": "none",
            "connected": false,
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use std::sync::Arc;
    use tower::ServiceExt;

    use crate::handlers::tests::{body_json, empty_router_state};

    #[tokio::test]
    async fn opa_health_returns_200_when_no_engine() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/v1/governance/opa/health", axum::routing::get(opa_health))
            .layer(axum::extract::Extension(state));

        let req = Request::builder()
            .uri("/v1/governance/opa/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), 200);
    }

    #[tokio::test]
    async fn opa_health_response_shape() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/v1/governance/opa/health", axum::routing::get(opa_health))
            .layer(axum::extract::Extension(state));

        let req = Request::builder()
            .uri("/v1/governance/opa/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        let body = body_json(resp).await;
        assert!(body.get("engine").is_some());
        assert!(body.get("connected").is_some());
    }
}
