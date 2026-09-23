use axum::Json;
use serde_json::Value;
use std::sync::LazyLock;
use utoipa::OpenApi;

use crate::handlers;

/// OpenAPI specification aggregating all annotated gateway endpoints.
#[derive(utoipa::OpenApi)]
#[openapi(
    info(
        title = "Rust AI Gateway",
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
