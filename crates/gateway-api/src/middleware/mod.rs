mod auth;
mod cache;
mod cost_meter;
mod rate_limit;

pub(crate) use auth::auth;
pub(crate) use cache::cache;
pub(crate) use cost_meter::cost_meter;
pub(crate) use rate_limit::rate_limit;

use axum::extract::{Extension, Request};
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

use gateway_events::types::GatewayEvent;

use crate::AppState;

/// Newtype for passing request_id through axum extensions.
#[derive(Clone)]
pub(crate) struct RequestId(pub String);

/// Event publishing middleware: publishes `ResponseSent` after the handler
/// completes. Runs innermost so it fires closest to the actual response.
pub(crate) async fn event_publish(
    Extension(state): Extension<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let rid = request
        .extensions()
        .get::<RequestId>()
        .map(|r| r.0.clone())
        .unwrap_or_default();

    let response = next.run(request).await;

    state.event_bus.publish(GatewayEvent::ResponseSent {
        request_id: rid,
        status_code: response.status().as_u16(),
    });

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use gateway_core::cache::{CacheInstances, SessionCache};
    use gateway_core::hot_reload::Rebuildable;
    use gateway_core::middleware::ChatCache;
    use std::collections::HashMap;
    use tower::ServiceExt;

    fn test_config() -> gateway_config::schema::GatewayConfig {
        let mut providers = HashMap::new();
        providers.insert(
            "openai".to_string(),
            gateway_config::schema::ProviderConfig {
                api_key: "test-key".to_string(),
                base_url: "https://api.openai.com/v1".to_string(),
                models: vec!["gpt-4".to_string()],
                rate_limit: None,
                deployment: None,
                api_version: None,
                project: None,
                location: None,
                access_key: None,
                secret_key: None,
                region: None,
                connection_pool: None,
                tls: None,
            },
        );
        gateway_config::schema::GatewayConfig {
            server: gateway_config::schema::ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 0,
                workers: 1,
                tls: Default::default(),
                http2: Default::default(),
                http3: Default::default(),
                limits: Default::default(),
            },
            providers,
            routing: gateway_config::schema::RoutingConfig {
                default_provider: "openai".to_string(),
                fallback_providers: vec![],
            },
            cache: gateway_config::schema::CacheConfig::default(),
            telemetry: gateway_config::schema::TelemetryConfig::default(),
            metering: gateway_config::schema::MeteringConfig::default(),
            auth: gateway_config::schema::AuthConfig::default(),
            storage: gateway_config::schema::StorageConfig::default(),
            usage_telemetry: gateway_config::schema::UsageTelemetryConfig::default(),
            events: gateway_config::schema::EventConfig::default(),
            mcp: Default::default(),
            governance: None,
        }
    }

    /// Build a test AppState with the given config.
    async fn test_state() -> Arc<crate::AppState> {
        let config = test_config();
        let router = gateway_core::router::Router::new(&config).expect("router");
        let (_, _, instruments) = gateway_core::telemetry::init(&config.telemetry).unwrap();
        let event_bus = gateway_events::EventBus::new(256);
        let cache_instances = Arc::new(CacheInstances::from_config(&config.cache).await.unwrap());
        Arc::new(crate::AppState {
            router: Rebuildable::new(router),
            rate_limiter: Rebuildable::new(gateway_core::middleware::ProviderRateLimiter::with_backend(
                &config.providers,
                cache_instances.rate_limit(),
            )),
            key_rate_limiter: Rebuildable::new(gateway_core::middleware::KeyRateLimiter::from_config(
                config.auth.rate_limit.as_ref(),
            )),
            cache: Arc::new(ChatCache::from_backend(cache_instances.response().clone())),
            session: Arc::new(SessionCache::new(cache_instances.session())),
            cache_instances,
            auth: Rebuildable::new(gateway_core::middleware::AuthValidator::new(
                config.auth.api_keys.clone(),
                config.auth.required,
            )),
            cost_meter: Arc::new(gateway_core::middleware::CostMeter::new(&config.metering)),
            instruments: Arc::new(instruments),
            readiness_targets: vec![],
            storage: None,
            auth_manager: None,
            key_store: None,
            jwt: None,
            usage_telemetry: Arc::new(gateway_core::usage_telemetry::UsageTelemetry::new(
                &config.usage_telemetry,
            )),
            event_bus: event_bus.clone(),
            plugin_manager: Arc::new(gateway_events::PluginManager::new(event_bus)),
            plugin_registry: Arc::new(gateway_events::PluginRegistry::new()),
            subscription_store: Arc::new(gateway_events::SubscriptionStore::new()),
            mcp_registry: Arc::new(gateway_core::mcp::McpRegistry::new()),
            mcp_config_enabled: false,
            password_auth_disabled: false,
            governance_engine: None,
            config,
        })
    }

    /// Simple handler that returns 200 OK.
    async fn ok_handler() -> StatusCode {
        StatusCode::OK
    }

    // ── Auth middleware ─────────────────────────────────────────────

    #[tokio::test]
    async fn auth_passes_public_routes_without_key() {
        let state = test_state().await;
        let app = Router::new()
            .route("/health", get(ok_handler))
            .layer(axum::middleware::from_fn_with_state(state.clone(), auth))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn auth_rejects_protected_route_without_key() {
        let state = test_state().await;
        let app = Router::new()
            .route("/v1/models", get(ok_handler))
            .layer(axum::middleware::from_fn_with_state(state.clone(), auth))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn auth_generates_request_id() {
        let state = test_state().await;
        let mut rx = state.event_bus.subscribe();

        let app = Router::new()
            .route("/health", get(ok_handler))
            .layer(axum::middleware::from_fn_with_state(state.clone(), auth))
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let _resp = app.oneshot(req).await.unwrap();

        // Auth middleware publishes RequestReceived for every request
        let event = rx.recv().await.expect("should receive RequestReceived");
        assert!(matches!(event, GatewayEvent::RequestReceived { .. }));
    }

    // ── Event publish middleware ────────────────────────────────────

    #[tokio::test]
    async fn event_publish_records_response_status() {
        let state = test_state().await;
        let mut rx = state.event_bus.subscribe();

        let app = Router::new()
            .route("/test", get(ok_handler))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                event_publish,
            ))
            .layer(Extension(state));

        let req = Request::builder().uri("/test").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let event = rx.recv().await.expect("should receive ResponseSent");
        match event {
            GatewayEvent::ResponseSent { status_code, .. } => {
                assert_eq!(status_code, 200);
            }
            other => panic!("expected ResponseSent, got {other:?}"),
        }
    }

    // ── Full middleware stack ───────────────────────────────────────

    #[tokio::test]
    async fn full_stack_auth_rejects_unauthorized_chat() {
        let state = test_state().await;
        let app = Router::new()
            .route("/v1/chat/completions", get(ok_handler))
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
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/v1/chat/completions")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn full_stack_allows_health_through_auth() {
        let state = test_state().await;
        let app = Router::new()
            .route("/health", get(ok_handler))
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
            .layer(Extension(state));

        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    // ── Cache middleware pass-through ───────────────────────────────

    #[tokio::test]
    async fn cache_passes_non_post_requests() {
        let state = test_state().await;

        let app = Router::new()
            .route("/test", get(ok_handler))
            .layer(axum::middleware::from_fn_with_state(state.clone(), cache))
            .layer(Extension(state));

        // GET request should pass through cache middleware unchanged
        let req = Request::builder().uri("/test").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
