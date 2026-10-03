use axum::Json;
use axum::extract::{Extension, Path};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use gateway_config::schema::ProviderConfig;
use gateway_core::router::{ProviderSummary, RegistryError};
use gateway_events::types::GatewayEvent;
use serde::Deserialize;
use std::sync::Arc;

use crate::AppState;

// ── Existing health handlers (unchanged) ──────────────────────────

/// GET /v1/providers/health — return health status for all providers (admin only).
pub async fn providers_health(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    // Auth is enforced by the auth middleware layer on protected routes.
    // This endpoint is registered under /v1/ which requires auth.
    let providers: Vec<serde_json::Value> = state
        .readiness_targets
        .read()
        .expect("readiness_targets lock poisoned")
        .iter()
        .map(|(name, base_url, _)| {
            serde_json::json!({
                "name": name,
                "base_url": base_url,
                "status": "unknown",
                "last_check": null,
                "latency_ms": null
            })
        })
        .collect();

    Json(serde_json::json!({ "providers": providers }))
}

/// POST /v1/providers/:name/health — trigger a health check for one provider.
pub async fn provider_health_check(
    Extension(state): Extension<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    // Find the provider (clone out of the lock — health check awaits below).
    let provider = state
        .readiness_targets
        .read()
        .expect("readiness_targets lock poisoned")
        .iter()
        .find(|(n, _, _)| n == &name)
        .cloned();
    match provider {
        Some((name, base_url, api_key)) => {
            let url = format!("{}/models", base_url.trim_end_matches('/'));
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap_or_default();
            let start = std::time::Instant::now();
            let result = client
                .get(&url)
                .header("Authorization", format!("Bearer {}", api_key))
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await;
            let latency = start.elapsed().as_millis() as u64;

            let status = match result {
                Ok(resp) if resp.status().is_success() => "healthy",
                Ok(resp) if resp.status().is_server_error() => "unhealthy",
                Ok(_) => "degraded",
                Err(_) => "unhealthy",
            };

            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "name": name,
                    "status": status,
                    "latency_ms": latency
                })),
            )
                .into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": format!("Provider '{}' not found", name) })),
        )
            .into_response(),
    }
}

// ── Provider CRUD ─────────────────────────────────────────────────

/// Request body for POST/PUT provider endpoints: a provider name plus the
/// provider configuration fields flattened to the top level.
#[derive(Deserialize)]
pub struct ProviderUpsertRequest {
    name: String,
    #[serde(flatten)]
    config: ProviderConfig,
}

/// GET /v1/providers — list all active providers as redacted summaries.
pub async fn list_providers(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    let providers: Vec<serde_json::Value> = state
        .provider_registry
        .list_summaries()
        .iter()
        .map(summary_json)
        .collect();
    Json(serde_json::json!({ "providers": providers }))
}

/// GET /v1/providers/:name — return one provider's redacted summary.
pub async fn get_provider(Extension(state): Extension<Arc<AppState>>, Path(name): Path<String>) -> impl IntoResponse {
    match state.provider_registry.get(&name) {
        Some(config) => (StatusCode::OK, Json(config_summary(&name, &config))).into_response(),
        None => not_found(&name).into_response(),
    }
}

/// POST /v1/providers — register a new dynamic provider.
///
/// Caveat: for provider names that match a statically configured provider,
/// the built-in OpenAI provider implementation may ignore the request's
/// model list (it uses its own); CustomProvider honors config.models.
/// Registry stores the config as submitted; routing follows provider
/// implementation semantics.
pub async fn create_provider(
    Extension(state): Extension<Arc<AppState>>,
    Json(body): Json<ProviderUpsertRequest>,
) -> impl IntoResponse {
    let ProviderUpsertRequest { name, config } = body;
    if let Err(err) = state.provider_registry.add(&name, config.clone()) {
        return registry_error_response(err).into_response();
    }
    if let Err(resp) = swap_router_and_targets(&state).await {
        return resp.into_response();
    }
    state.event_bus.publish(GatewayEvent::ProviderAdded {
        name: name.clone(),
        models: config.models.clone(),
    });
    (StatusCode::CREATED, Json(config_summary(&name, &config))).into_response()
}

/// PUT /v1/providers/:name — update an existing provider's configuration.
///
/// The path name wins: any `name` in the request body is ignored.
///
/// Caveat: for provider names that match a statically configured provider,
/// the built-in OpenAI provider implementation may ignore the request's
/// model list (it uses its own); CustomProvider honors config.models.
/// Registry stores the config as submitted; routing follows provider
/// implementation semantics.
pub async fn update_provider(
    Extension(state): Extension<Arc<AppState>>,
    Path(name): Path<String>,
    Json(body): Json<ProviderUpsertRequest>,
) -> impl IntoResponse {
    // Path name wins; body name is ignored.
    let ProviderUpsertRequest { config, .. } = body;
    if let Err(err) = state.provider_registry.update(&name, config.clone()) {
        return registry_error_response(err).into_response();
    }
    if let Err(resp) = swap_router_and_targets(&state).await {
        return resp.into_response();
    }
    // No event for update.
    (StatusCode::OK, Json(config_summary(&name, &config))).into_response()
}

/// DELETE /v1/providers/:name — remove a provider (tombstones static names).
pub async fn delete_provider(
    Extension(state): Extension<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    if let Err(err) = state.provider_registry.remove(&name) {
        return registry_error_response(err).into_response();
    }
    if let Err(resp) = swap_router_and_targets(&state).await {
        return resp.into_response();
    }
    state
        .event_bus
        .publish(GatewayEvent::ProviderRemoved { name: name.clone() });
    (StatusCode::OK, Json(serde_json::json!({ "removed": name }))).into_response()
}

// ── Private helpers ───────────────────────────────────────────────

/// JSON for a redacted provider summary. `ProviderSummary` does not derive
/// `Serialize`, so the shape is built here (secrets never included).
fn summary_json(summary: &ProviderSummary) -> serde_json::Value {
    serde_json::json!({
        "name": summary.name,
        "models": summary.models,
        "base_url": summary.base_url,
        "has_api_key": summary.has_api_key,
    })
}

/// JSON summary constructed from a provider config (POST/PUT responses).
fn config_summary(name: &str, config: &ProviderConfig) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "models": config.models,
        "base_url": config.base_url,
        "has_api_key": !config.api_key.is_empty(),
    })
}

fn not_found(name: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "error": { "type": "not_found", "message": format!("provider '{name}' not found") }
        })),
    )
}

fn registry_error_response(err: RegistryError) -> (StatusCode, Json<serde_json::Value>) {
    let (status, err_type, message) = match &err {
        RegistryError::Duplicate(_) => (StatusCode::CONFLICT, "conflict", err.to_string()),
        RegistryError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found", err.to_string()),
        RegistryError::Invalid { field, reason } => (
            StatusCode::BAD_REQUEST,
            "invalid_provider_config",
            format!("{field}: {reason}"),
        ),
        // RegistryError is #[non_exhaustive] — unknown variants get a 400.
        _ => (
            StatusCode::BAD_REQUEST,
            "invalid_provider_config",
            err.to_string(),
        ),
    };
    (
        status,
        Json(serde_json::json!({ "error": { "type": err_type, "message": message } })),
    )
}

/// Rebuild the core router from registry state and sync readiness targets.
///
/// Called after every successful registry mutation. NOTE ordering caveat:
/// the registry mutates first; if this rebuild fails the registry keeps the
/// mutation and the caller receives a 500.
async fn swap_router_and_targets(state: &Arc<AppState>) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    let (dynamic, removed) = state.provider_registry.rebuild_args();
    let new_router =
        gateway_core::router::Router::rebuild_with_dynamic(&state.config, &dynamic, &removed).map_err(|err| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": { "type": "router_error", "message": err.to_string() }
                })),
            )
        })?;
    // Registry has mutated; swap in the rebuilt router. `Rebuildable::replace`
    // uses `blocking_write`, which panics when polled on the async runtime
    // thread — run the swap on the blocking pool (legal context for it).
    let state_for_swap = Arc::clone(state);
    tokio::task::spawn_blocking(move || state_for_swap.router.replace(new_router))
        .await
        .map_err(|err| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": { "type": "router_error", "message": err.to_string() }
                })),
            )
        })?;
    *state
        .readiness_targets
        .write()
        .expect("readiness_targets lock poisoned") = state
        .provider_registry
        .snapshot()
        .iter()
        .map(|(name, config)| {
            (
                name.clone(),
                config.base_url.clone(),
                config.api_key.clone(),
            )
        })
        .collect();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::tests::{
        EnterpriseStateOpts, body_json, enterprise_state, state_with_readiness_targets, test_config,
    };
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use tokio::sync::broadcast::error::TryRecvError;
    use tower::ServiceExt;

    fn crud_router(state: Arc<AppState>) -> axum::Router {
        axum::Router::new()
            .route("/v1/providers", get(list_providers).post(create_provider))
            .route(
                "/v1/providers/:name",
                get(get_provider)
                    .put(update_provider)
                    .delete(delete_provider),
            )
            .layer(axum::Extension(state))
    }

    fn health_router(state: Arc<AppState>) -> axum::Router {
        axum::Router::new()
            .route("/v1/providers/health", get(providers_health))
            .route(
                "/v1/providers/:name/health",
                axum::routing::post(provider_health_check),
            )
            .layer(axum::Extension(state))
    }

    async fn call(
        state: &Arc<AppState>,
        method: &str,
        uri: &str,
        body: Option<serde_json::Value>,
    ) -> axum::response::Response {
        let builder = Request::builder().method(method).uri(uri);
        let req = match body {
            Some(value) => builder
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&value).unwrap()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        crud_router(state.clone()).oneshot(req).await.unwrap()
    }

    fn readiness_contains(state: &AppState, name: &str) -> bool {
        state
            .readiness_targets
            .read()
            .expect("readiness_targets lock poisoned")
            .iter()
            .any(|(n, _, _)| n == name)
    }

    fn azure_body() -> serde_json::Value {
        serde_json::json!({
            "name": "azure",
            "api_key": "azure-secret-key",
            "base_url": "https://azure.example.com/v1",
            "models": ["gpt-4o"],
        })
    }

    async fn seeded_state() -> Arc<AppState> {
        enterprise_state(&test_config(), EnterpriseStateOpts::default()).await
    }

    #[tokio::test]
    async fn test_list_providers_sorted_and_redacted() {
        let state = seeded_state().await;
        call(&state, "POST", "/v1/providers", Some(azure_body())).await;
        call(
            &state,
            "POST",
            "/v1/providers",
            Some(serde_json::json!({
                "name": "anthropic",
                "api_key": "anthropic-secret-key",
                "base_url": "https://api.anthropic.example/v1",
                "models": ["claude-3"],
            })),
        )
        .await;

        let resp = call(&state, "GET", "/v1/providers", None).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let names: Vec<&str> = body["providers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["anthropic", "azure", "openai"]);
        let body_str = body.to_string();
        assert!(!body_str.contains("azure-secret-key"));
        assert!(!body_str.contains("anthropic-secret-key"));
        assert!(!body_str.contains("test-key"));
        assert_eq!(body["providers"][0]["has_api_key"], true);
    }

    #[tokio::test]
    async fn test_get_provider_returns_summary() {
        let state = seeded_state().await;
        let resp = call(&state, "GET", "/v1/providers/openai", None).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["name"], "openai");
        assert_eq!(body["base_url"], "https://api.openai.com/v1");
        assert_eq!(body["has_api_key"], true);
        assert!(!body.to_string().contains("test-key"));
    }

    #[tokio::test]
    async fn test_get_provider_unknown_returns_404() {
        let state = seeded_state().await;
        let resp = call(&state, "GET", "/v1/providers/ghost", None).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "not_found");
    }

    #[tokio::test]
    async fn test_post_custom_provider_created_and_redacted() {
        let state = seeded_state().await;
        let mut rx = state.event_bus.subscribe();

        let resp = call(&state, "POST", "/v1/providers", Some(azure_body())).await;
        assert_eq!(resp.status(), StatusCode::CREATED);
        let body = body_json(resp).await;
        assert_eq!(body["name"], "azure");
        assert_eq!(body["base_url"], "https://azure.example.com/v1");
        assert_eq!(body["models"][0], "gpt-4o");
        assert_eq!(body["has_api_key"], true);
        // Secret must not appear anywhere in the response body.
        assert!(body.get("api_key").is_none());
        assert!(!body.to_string().contains("azure-secret-key"));

        assert!(state.provider_registry.get("azure").is_some());
        assert!(readiness_contains(&state, "azure"));
        let router = state.router.read().await;
        assert!(router.available_providers().contains(&"azure"));

        let event = rx.try_recv().expect("ProviderAdded should be published");
        match event {
            GatewayEvent::ProviderAdded { name, models } => {
                assert_eq!(name, "azure");
                assert_eq!(models, vec!["gpt-4o".to_string()]);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_post_duplicate_returns_409() {
        let state = seeded_state().await;
        let resp = call(
            &state,
            "POST",
            "/v1/providers",
            Some(serde_json::json!({
                "name": "openai",
                "api_key": "another-key",
                "base_url": "https://api.openai.com/v1",
            })),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::CONFLICT);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "conflict");
    }

    #[tokio::test]
    async fn test_post_empty_api_key_returns_400() {
        let state = seeded_state().await;
        let resp = call(
            &state,
            "POST",
            "/v1/providers",
            Some(serde_json::json!({
                "name": "broken",
                "api_key": "",
                "base_url": "https://broken.example.com/v1",
            })),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "invalid_provider_config");
        assert!(
            body["error"]["message"]
                .as_str()
                .unwrap()
                .contains("api_key")
        );
        assert!(state.provider_registry.get("broken").is_none());
    }

    #[tokio::test]
    async fn test_put_updates_base_url_and_get_reflects() {
        let state = seeded_state().await;
        call(&state, "POST", "/v1/providers", Some(azure_body())).await;

        // Subscribe after the create event so the channel is empty.
        let mut rx = state.event_bus.subscribe();
        let resp = call(
            &state,
            "PUT",
            "/v1/providers/azure",
            Some(serde_json::json!({
                "name": "azure-ignored",
                "api_key": "new-secret",
                "base_url": "https://new.example.com/v1",
                "models": ["gpt-4o-mini"],
            })),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        // Path name wins; body name ignored.
        assert_eq!(body["name"], "azure");
        assert_eq!(body["base_url"], "https://new.example.com/v1");
        assert!(!body.to_string().contains("new-secret"));

        // Update must not publish an event.
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));

        let resp = call(&state, "GET", "/v1/providers/azure", None).await;
        let body = body_json(resp).await;
        assert_eq!(body["base_url"], "https://new.example.com/v1");
        assert_eq!(body["models"][0], "gpt-4o-mini");
    }

    #[tokio::test]
    async fn test_put_unknown_returns_404() {
        let state = seeded_state().await;
        let resp = call(
            &state,
            "PUT",
            "/v1/providers/ghost",
            Some(serde_json::json!({
                "name": "ghost",
                "api_key": "k",
                "base_url": "https://ghost.example.com/v1",
            })),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "not_found");
    }

    #[tokio::test]
    async fn test_delete_provider_removes_and_publishes() {
        let state = seeded_state().await;
        call(&state, "POST", "/v1/providers", Some(azure_body())).await;
        let mut rx = state.event_bus.subscribe();

        let resp = call(&state, "DELETE", "/v1/providers/azure", None).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["removed"], "azure");

        assert!(state.provider_registry.get("azure").is_none());
        assert!(!readiness_contains(&state, "azure"));
        let router = state.router.read().await;
        assert!(!router.available_providers().contains(&"azure"));

        let event = rx.try_recv().expect("ProviderRemoved should be published");
        match event {
            GatewayEvent::ProviderRemoved { name } => assert_eq!(name, "azure"),
            other => panic!("unexpected event: {other:?}"),
        }

        let resp = call(&state, "GET", "/v1/providers/azure", None).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_providers_health_lists_readiness_targets() {
        let state = state_with_readiness_targets(vec![(
            "openai".to_string(),
            "https://api.openai.com/v1".to_string(),
            "test-key".to_string(),
        )])
        .await;
        let req = Request::builder()
            .uri("/v1/providers/health")
            .body(Body::empty())
            .unwrap();
        let resp = health_router(state).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["providers"][0]["name"], "openai");
        assert_eq!(body["providers"][0]["status"], "unknown");
    }

    #[tokio::test]
    async fn test_provider_health_check_unknown_returns_404() {
        let state = state_with_readiness_targets(vec![]).await;
        let req = Request::builder()
            .method("POST")
            .uri("/v1/providers/ghost/health")
            .body(Body::empty())
            .unwrap();
        let resp = health_router(state).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }
}
