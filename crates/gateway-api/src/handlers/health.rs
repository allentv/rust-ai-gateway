use axum::Json;
use serde_json::{Value, json};

/// Health check endpoint — returns service status and version.
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        get,
        path = "/health",
        responses(
            (status = 200, description = "Service is healthy", body = Value),
        ),
        tag = "health"
    )
)]
pub async fn health_check() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "tributary-gateway",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::Request;
    use tower::ServiceExt;

    use crate::handlers::tests::{body_json, empty_router_state};

    #[tokio::test]
    async fn test_health_check_returns_ok() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/health", axum::routing::get(health_check))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        assert_eq!(resp.status(), 200);
    }

    #[tokio::test]
    async fn test_health_check_response_shape() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/health", axum::routing::get(health_check))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;
        assert!(body.get("status").is_some());
        assert!(body.get("version").is_some());
    }

    #[tokio::test]
    async fn test_health_check_get_only() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/health", axum::routing::get(health_check))
            .layer(Extension(state));

        let req = Request::builder()
            .method("POST")
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        assert_eq!(resp.status(), 405);
    }
}
