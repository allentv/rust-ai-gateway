use std::sync::Arc;

use axum::routing::{get, post};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::AppState;
use crate::handlers;
use crate::middleware::{auth, cache, cost_meter, event_publish, rate_limit, rbac};
use crate::ui;
use gateway_core::governance::middleware::GovernanceLayer;
use handlers::mcp::require_admin_key;

/// Build the axum Router with all routes and middleware layers.
pub fn build_router(state: Arc<AppState>) -> axum::Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([
            "x-tributary-usage-input-tokens".parse().unwrap(),
            "x-tributary-usage-output-tokens".parse().unwrap(),
            "x-tributary-usage-total-tokens".parse().unwrap(),
            "x-tributary-cost-micros".parse().unwrap(),
        ]);

    let router = axum::Router::new()
        .route("/health", get(handlers::health::health_check))
        .route("/ready", get(handlers::readiness::readiness_check))
        .route(
            "/v1/chat/completions",
            post(handlers::chat::chat_completion),
        )
        .route("/v1/models", get(handlers::models::list_models))
        .route("/v1/cache/stats", get(handlers::cache::cache_stats))
        .route(
            "/v1/cache",
            axum::routing::delete(handlers::cache::cache_clear),
        );

    // Conditionally add OpenAPI spec endpoint
    #[cfg(feature = "openapi")]
    let router = router.route("/openapi.json", get(crate::openapi::openapi_handler));

    router
        // User management
        .route(
            "/v1/users",
            get(handlers::users::list_users).post(handlers::users::create_user),
        )
        .route(
            "/v1/users/:id",
            get(handlers::users::get_user)
                .patch(handlers::users::update_user)
                .delete(handlers::users::delete_user),
        )
        .route(
            "/v1/users/:id/role",
            axum::routing::patch(handlers::users::set_user_role),
        )
        // Authentication
        .route("/v1/auth/login", post(handlers::auth::login))
        // SSO (OIDC login/callback + SAML ACS)
        .route("/v1/sso/login", get(handlers::sso::login))
        .route("/v1/sso/callback", get(handlers::sso::callback))
        .route("/saml/acs", post(handlers::sso::saml_acs))
        // Invitation management
        .route(
            "/v1/invitations",
            post(handlers::invitations::create_invitation),
        )
        .route(
            "/v1/invitations/:token/accept",
            post(handlers::invitations::accept_invitation),
        )
        // Usage telemetry
        .route("/v1/usage/stats", get(handlers::usage::usage_stats))
        // API key management
        .route(
            "/v1/keys",
            get(handlers::keys::list_keys).post(handlers::keys::create_key),
        )
        .route(
            "/v1/keys/:id",
            get(handlers::keys::get_key)
                .put(handlers::keys::update_key)
                .delete(handlers::keys::revoke_key),
        )
        .route("/v1/keys/:id/requests", get(handlers::keys::key_requests))
        // Error monitoring
        .route("/v1/errors/stats", get(handlers::errors::error_stats))
        // Provider health
        .route(
            "/v1/providers/health",
            get(handlers::providers::providers_health),
        )
        .route(
            "/v1/providers/:name/health",
            post(handlers::providers::provider_health_check),
        )
        // Provider management (admin via RBAC layer)
        .route(
            "/v1/providers",
            get(handlers::providers::list_providers).post(handlers::providers::create_provider),
        )
        .route(
            "/v1/providers/:name",
            get(handlers::providers::get_provider)
                .put(handlers::providers::update_provider)
                .delete(handlers::providers::delete_provider),
        )
        // Audit log query + export
        .route("/v1/audit", get(handlers::audit::list))
        .route("/v1/audit/export", get(handlers::audit::export))
        // Event management
        .route("/events", get(handlers::events::list_event_types))
        .route(
            "/events/subscribe",
            post(handlers::events::create_subscription),
        )
        .route(
            "/events/subscribe/:id",
            axum::routing::delete(handlers::events::delete_subscription),
        )
        .route(
            "/events/subscriptions",
            get(handlers::events::list_subscriptions),
        )
        // Event streaming
        .route("/events/stream", get(handlers::events::sse_stream))
        .route("/events/ws", get(handlers::events::ws_stream))
        // Governance — OPA health
        .route(
            "/v1/governance/opa/health",
            get(handlers::governance::opa_health),
        )
        // MCP Gateway — public tool listing/calling
        .route("/v1/mcp/tools/list", post(handlers::mcp::list_tools))
        .route("/v1/mcp/tools/call", post(handlers::mcp::call_tool))
        .route("/v1/mcp/servers", get(handlers::mcp::list_servers))
        // MCP server management — admin-only (register/delete)
        .nest(
            "/v1/mcp/servers",
            axum::Router::new()
                .route("/", post(handlers::mcp::register_server))
                .route("/:id", axum::routing::delete(handlers::mcp::remove_server))
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    require_admin_key,
                )),
        )
        // Playground UI
        .route("/ui", get(ui::serve_ui))
        .route("/ui/*path", get(ui::serve_ui_path))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            event_publish,
        ))
        .layer(axum::middleware::from_fn_with_state(state.clone(), cache))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            cost_meter,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            rate_limit,
        ))
        // RBAC: inner to auth (Claims already inserted), outer to rate_limit
        .layer(axum::middleware::from_fn_with_state(state.clone(), rbac))
        .layer(axum::middleware::from_fn_with_state(state.clone(), auth))
        .layer(governance_layer(&state))
        .layer(axum::extract::Extension(state))
}

/// Build the governance middleware layer if an engine is configured.
fn governance_layer(state: &AppState) -> GovernanceLayer {
    let engine = state
        .governance_engine
        .clone()
        .unwrap_or_else(|| Arc::new(gateway_core::governance::engine::BuiltinEngine));
    GovernanceLayer::new(engine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::tests::{make_state, test_config};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    /// Regression: nothing except `main.rs` ever called `build_router`, so a
    /// construction panic (axum 0.7 rejects `route("")` inside a nest) shipped
    /// undetected and only surfaced when booting the release image by hand.
    #[tokio::test]
    async fn build_router_constructs_and_routes() {
        let state = make_state(&test_config()).await;
        let app = build_router(state);

        // Full production stack answers the health probe.
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // POST /v1/mcp/servers is registered inside the nested admin router;
        // the request must reach middleware/handler (401/403/400), never 404.
        let resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/mcp/servers")
                    .header("content-type", "application/json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(resp.status(), StatusCode::NOT_FOUND);
    }
}
