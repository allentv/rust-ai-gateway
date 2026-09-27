use std::sync::Arc;

use axum::routing::{get, post};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::AppState;
use crate::handlers;
use crate::middleware::{auth, cache, cost_meter, event_publish, rate_limit};
use crate::ui;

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
        // Authentication
        .route("/v1/auth/login", post(handlers::auth::login))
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
            get(handlers::keys::get_key).delete(handlers::keys::revoke_key),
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
        // MCP Gateway
        .route(
            "/v1/mcp/tools/list",
            post(handlers::mcp::list_tools),
        )
        .route(
            "/v1/mcp/tools/call",
            post(handlers::mcp::call_tool),
        )
        .route(
            "/v1/mcp/servers",
            get(handlers::mcp::list_servers)
                .post(handlers::mcp::register_server),
        )
        .route(
            "/v1/mcp/servers/:id",
            axum::routing::delete(handlers::mcp::remove_server),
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
        .layer(axum::middleware::from_fn_with_state(state.clone(), auth))
        .layer(axum::extract::Extension(state))
}
