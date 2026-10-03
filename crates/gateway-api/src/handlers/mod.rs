pub mod auth;
pub mod cache;
pub mod chat;
pub mod errors;
pub mod events;
pub mod governance;
pub mod health;
pub mod invitations;
pub mod keys;
pub mod mcp;
pub mod models;
pub mod providers;
pub mod readiness;
pub mod usage;
pub mod users;

#[cfg(test)]
pub(crate) mod tests {
    use crate::AppState;
    use axum::response::Response;
    use gateway_config::schema::{
        AuthConfig, CacheConfig, GatewayConfig, MeteringConfig, ProviderConfig, RoutingConfig, ServerConfig,
        StorageConfig,
    };
    use gateway_core::cache::{CacheInstances, SessionCache};
    use gateway_core::hot_reload::Rebuildable;
    use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, ProviderRateLimiter};
    use gateway_core::router::Router as CoreRouter;
    use gateway_events::{EventBus, PluginManager, PluginRegistry, SubscriptionStore};
    use serde_json::Value;
    use std::collections::HashMap;
    use std::sync::Arc;

    pub(crate) fn test_config() -> GatewayConfig {
        let mut providers = HashMap::new();
        providers.insert(
            "openai".to_string(),
            ProviderConfig {
                api_key: "test-key".to_string(),
                base_url: "https://api.openai.com/v1".to_string(),
                models: vec!["gpt-4".to_string(), "gpt-3.5-turbo".to_string()],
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
        GatewayConfig {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 0,
                workers: 1,
                tls: Default::default(),
                http2: Default::default(),
                http3: Default::default(),
                limits: Default::default(),
            },
            providers,
            routing: RoutingConfig {
                default_provider: "openai".to_string(),
                fallback_providers: vec![],
            },
            cache: CacheConfig::default(),
            telemetry: Default::default(),
            metering: MeteringConfig::default(),
            auth: AuthConfig::default(),
            storage: StorageConfig::default(),
            usage_telemetry: Default::default(),
            events: Default::default(),
            mcp: Default::default(),
            governance: None,
            virtual_keys: Default::default(),
            audit: Default::default(),
            alerting: Default::default(),
        }
    }

    pub(crate) async fn make_state(config: &GatewayConfig) -> Arc<AppState> {
        let router = CoreRouter::new(config).expect("Failed to create test router");
        let (_, _, instruments) =
            gateway_core::telemetry::init(&config.telemetry).expect("telemetry init must not fail");
        let event_bus = EventBus::new(1024);
        let plugin_manager = Arc::new(PluginManager::new(event_bus.clone()));
        let cache_instances = Arc::new(CacheInstances::from_config(&config.cache).await.unwrap());
        Arc::new(AppState {
            router: Rebuildable::new(router),
            rate_limiter: Rebuildable::new(ProviderRateLimiter::with_backend(
                &config.providers,
                cache_instances.rate_limit(),
            )),
            key_rate_limiter: Rebuildable::new(gateway_core::middleware::KeyRateLimiter::from_config(
                config.auth.rate_limit.as_ref(),
            )),
            cache: Arc::new(ChatCache::from_backend(cache_instances.response().clone())),
            session: Arc::new(SessionCache::new(cache_instances.session())),
            cache_instances,
            auth: Rebuildable::new(AuthValidator::new(
                config.auth.api_keys.clone(),
                config.auth.required,
            )),
            cost_meter: Arc::new(CostMeter::new(&config.metering)),
            instruments: Arc::new(instruments),
            readiness_targets: config
                .providers
                .iter()
                .map(|(name, p)| (name.clone(), p.base_url.clone(), p.api_key.clone()))
                .collect(),
            storage: None,
            auth_manager: None,
            key_store: None,
            jwt: None,
            usage_telemetry: Arc::new(gateway_core::usage_telemetry::UsageTelemetry::new(
                &config.usage_telemetry,
            )),
            event_bus,
            plugin_manager,
            plugin_registry: Arc::new(PluginRegistry::new()),
            subscription_store: Arc::new(SubscriptionStore::new()),
            mcp_registry: Arc::new(gateway_core::mcp::McpRegistry::new()),
            mcp_config_enabled: false,
            password_auth_disabled: false,
            governance_engine: None,
            config: config.clone(),
        })
    }

    pub(crate) async fn empty_router_state() -> Arc<AppState> {
        let config = test_config();
        let router = CoreRouter::new(&config).expect("Failed to create empty router");
        let (_, _, instruments) =
            gateway_core::telemetry::init(&config.telemetry).expect("telemetry init must not fail");
        let event_bus = EventBus::new(1024);
        let plugin_manager = Arc::new(PluginManager::new(event_bus.clone()));
        let cache_instances = Arc::new(CacheInstances::from_config(&config.cache).await.unwrap());
        Arc::new(AppState {
            router: Rebuildable::new(router),
            rate_limiter: Rebuildable::new(ProviderRateLimiter::with_backend(
                &config.providers,
                cache_instances.rate_limit(),
            )),
            key_rate_limiter: Rebuildable::new(gateway_core::middleware::KeyRateLimiter::from_config(
                config.auth.rate_limit.as_ref(),
            )),
            cache: Arc::new(ChatCache::from_backend(cache_instances.response().clone())),
            session: Arc::new(SessionCache::new(cache_instances.session())),
            cache_instances,
            auth: Rebuildable::new(AuthValidator::new(
                config.auth.api_keys.clone(),
                config.auth.required,
            )),
            cost_meter: Arc::new(CostMeter::new(&config.metering)),
            instruments: Arc::new(instruments),
            readiness_targets: vec![],
            storage: None,
            auth_manager: None,
            key_store: None,
            jwt: None,
            usage_telemetry: Arc::new(gateway_core::usage_telemetry::UsageTelemetry::new(
                &config.usage_telemetry,
            )),
            event_bus,
            plugin_manager,
            plugin_registry: Arc::new(PluginRegistry::new()),
            subscription_store: Arc::new(SubscriptionStore::new()),
            mcp_registry: Arc::new(gateway_core::mcp::McpRegistry::new()),
            mcp_config_enabled: false,
            password_auth_disabled: false,
            governance_engine: None,
            config: config.clone(),
        })
    }

    pub(crate) async fn state_with_readiness_targets(targets: Vec<(String, String, String)>) -> Arc<AppState> {
        let config = test_config();
        let router = CoreRouter::new(&config).expect("Failed to create router");
        let (_, _, instruments) =
            gateway_core::telemetry::init(&config.telemetry).expect("telemetry init must not fail");
        let event_bus = EventBus::new(1024);
        let plugin_manager = Arc::new(PluginManager::new(event_bus.clone()));
        let cache_instances = Arc::new(CacheInstances::from_config(&config.cache).await.unwrap());
        Arc::new(AppState {
            router: Rebuildable::new(router),
            rate_limiter: Rebuildable::new(ProviderRateLimiter::with_backend(
                &config.providers,
                cache_instances.rate_limit(),
            )),
            key_rate_limiter: Rebuildable::new(gateway_core::middleware::KeyRateLimiter::from_config(
                config.auth.rate_limit.as_ref(),
            )),
            cache: Arc::new(ChatCache::from_backend(cache_instances.response().clone())),
            session: Arc::new(SessionCache::new(cache_instances.session())),
            cache_instances,
            auth: Rebuildable::new(AuthValidator::new(
                config.auth.api_keys.clone(),
                config.auth.required,
            )),
            cost_meter: Arc::new(CostMeter::new(&config.metering)),
            instruments: Arc::new(instruments),
            readiness_targets: targets,
            storage: None,
            auth_manager: None,
            key_store: None,
            jwt: None,
            usage_telemetry: Arc::new(gateway_core::usage_telemetry::UsageTelemetry::new(
                &config.usage_telemetry,
            )),
            event_bus,
            plugin_manager,
            plugin_registry: Arc::new(PluginRegistry::new()),
            subscription_store: Arc::new(SubscriptionStore::new()),
            mcp_registry: Arc::new(gateway_core::mcp::McpRegistry::new()),
            mcp_config_enabled: false,
            password_auth_disabled: false,
            governance_engine: None,
            config: config.clone(),
        })
    }

    pub(crate) async fn body_json(resp: Response) -> Value {
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }
}
