use axum::Json;
use serde_json::Value;
use std::sync::LazyLock;
use utoipa::OpenApi;

use crate::handlers;

/// OpenAPI specification aggregating all annotated gateway endpoints.
#[derive(utoipa::OpenApi)]
#[openapi(
    info(
        title = "Tributary Gateway",
        version = env!("CARGO_PKG_VERSION"),
        description = "High-throughput, low-latency proxy for AI provider APIs"
    ),
    paths(
        handlers::chat::chat_completion,
        handlers::health::health_check,
        handlers::readiness::readiness_check,
        handlers::models::list_models,
        handlers::cache::cache_stats,
        handlers::cache::cache_clear,
    ),
    components(schemas(
        gateway_core::types::ChatRequest,
        gateway_core::types::ChatResponse,
        gateway_core::types::Message,
        gateway_core::types::Role,
        gateway_core::types::TokenUsage,
        gateway_core::types::ChatChunk,
        gateway_core::types::Delta,
    )),
    tags(
        (name = "chat", description = "Chat completion endpoints"),
        (name = "health", description = "Health and readiness probes"),
        (name = "models", description = "Model listing"),
        (name = "cache", description = "Cache management"),
    )
)]
pub struct ApiDoc;

/// Pre-built OpenAPI JSON, computed once at startup.
pub static OPENAPI_JSON: LazyLock<Value> = LazyLock::new(|| {
    let json_str = ApiDoc::openapi()
        .to_json()
        .expect("Failed to serialize OpenAPI spec");
    serde_json::from_str(&json_str).expect("Failed to parse OpenAPI spec JSON")
});

/// Handler for GET /openapi.json — serves the pre-built spec.
pub async fn openapi_handler() -> Json<&'static Value> {
    Json(&*OPENAPI_JSON)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;
    use utoipa::OpenApi;

    use crate::handlers::tests::{body_json, empty_router_state};

    #[tokio::test]
    async fn test_openapi_json_returns_200() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/openapi.json", axum::routing::get(openapi_handler))
            .layer(axum::extract::Extension(state));

        let req = Request::builder()
            .uri("/openapi.json")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        assert_eq!(resp.status(), 200);
    }

    #[tokio::test]
    async fn test_openapi_json_contains_all_endpoints() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/openapi.json", axum::routing::get(openapi_handler))
            .layer(axum::extract::Extension(state));

        let req = Request::builder()
            .uri("/openapi.json")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;

        // Verify it's a valid OpenAPI spec
        assert_eq!(body.get("openapi").and_then(|v| v.as_str()), Some("3.1.0"));

        // Verify all 6 endpoints are documented
        let paths = body.get("paths").expect("spec must have paths");
        assert!(paths.get("/health").is_some(), "missing /health path");
        assert!(paths.get("/ready").is_some(), "missing /ready path");
        assert!(
            paths.get("/v1/chat/completions").is_some(),
            "missing /v1/chat/completions path"
        );
        assert!(paths.get("/v1/models").is_some(), "missing /v1/models path");
        assert!(
            paths.get("/v1/cache/stats").is_some(),
            "missing /v1/cache/stats path"
        );
        assert!(paths.get("/v1/cache").is_some(), "missing /v1/cache path");
    }

    #[tokio::test]
    async fn test_openapi_json_version_matches_crate() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/openapi.json", axum::routing::get(openapi_handler))
            .layer(axum::extract::Extension(state));

        let req = Request::builder()
            .uri("/openapi.json")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;

        let version = body
            .get("info")
            .and_then(|info| info.get("version"))
            .and_then(|v| v.as_str())
            .expect("spec must have info.version");

        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn test_openapi_json_is_valid_json() {
        let state = empty_router_state().await;
        let app = Router::new()
            .route("/openapi.json", axum::routing::get(openapi_handler))
            .layer(axum::extract::Extension(state));

        let req = Request::builder()
            .uri("/openapi.json")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();

        let body = body_json(resp).await;

        // Should be parseable as a complete OpenAPI document
        assert!(body.is_object());
        assert!(body.get("openapi").is_some());
        assert!(body.get("info").is_some());
        assert!(body.get("paths").is_some());
    }

    #[test]
    fn test_openapi_spec_snapshot() {
        let spec = ApiDoc::openapi()
            .to_json()
            .expect("Failed to serialize OpenAPI spec");
        let pretty: serde_json::Value = serde_json::from_str(&spec).expect("Failed to parse OpenAPI spec");

        let baseline_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/openapi-baseline.json");

        if baseline_path.exists() {
            let baseline_str = std::fs::read_to_string(&baseline_path).expect("Failed to read baseline file");
            let baseline: serde_json::Value =
                serde_json::from_str(&baseline_str).expect("Failed to parse baseline JSON");

            // Compare paths to catch unintentional spec drift
            let spec_paths = pretty.get("paths").expect("spec must have paths");
            let baseline_paths = baseline.get("paths").expect("baseline must have paths");

            assert_eq!(
                spec_paths, baseline_paths,
                "OpenAPI spec paths differ from baseline. \
                 Run: cargo test --features openapi -- test_openapi_spec_snapshot \
                 to update, then copy tests/openapi-baseline.json from the new output."
            );
        } else {
            // First run: write baseline and fail so user commits it
            let pretty_str = serde_json::to_string_pretty(&pretty).unwrap();
            std::fs::create_dir_all(baseline_path.parent().unwrap()).ok();
            std::fs::write(&baseline_path, &pretty_str).expect("Failed to write baseline file");
            panic!(
                "Baseline created at {}. Please commit it and re-run tests.",
                baseline_path.display()
            );
        }
    }
}
