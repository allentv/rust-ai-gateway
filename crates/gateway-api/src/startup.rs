use std::sync::Arc;

use gateway_config::schema::GatewayConfig;
use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, KeyRateLimiter, ProviderRateLimiter};

use crate::AppState;

/// Initialize all gateway state from config: router, rate limiters, cache, storage.
pub async fn init_state(config: &GatewayConfig) -> anyhow::Result<Arc<AppState>> {
    // Initialize telemetry (no-op when disabled; never fail startup)
    match gateway_core::telemetry::init(&config.telemetry) {
        Ok(_) => tracing::info!("Telemetry initialized"),
        Err(e) => tracing::warn!("Telemetry initialization failed: {}", e),
    }

    let router = gateway_core::router::Router::new(config).expect("Failed to create router");
    let readiness_targets: Vec<(String, String, String)> = config
        .providers
        .iter()
        .map(|(name, p)| (name.clone(), p.base_url.clone(), p.api_key.clone()))
        .collect();

    let storage = match gateway_core::storage::StorageFactory::create(&config.storage).await {
        Ok(backend) => {
            if let Err(e) = backend.run_migrations().await {
                tracing::error!("Storage migrations failed: {}", e);
                return Err(anyhow::anyhow!("Storage migration failed: {}", e));
            }
            tracing::info!("Storage backend initialized: {}", config.storage.backend);
            Some(backend)
        }
        Err(e) => {
            tracing::error!("Storage initialization failed: {}", e);
            return Err(anyhow::anyhow!("Storage initialization failed: {}", e));
        }
    };

    Ok(Arc::new(AppState {
        router: Arc::new(router),
        rate_limiter: Arc::new(ProviderRateLimiter::from_config(&config.providers)),
        key_rate_limiter: Arc::new(KeyRateLimiter::from_config(config.auth.rate_limit.as_ref())),
        cache: Arc::new(
            ChatCache::new(&config.cache)
                .await
                .expect("Failed to create cache"),
        ),
        auth: Arc::new(AuthValidator::new(
            config.auth.api_keys.clone(),
            config.auth.required,
        )),
        cost_meter: Arc::new(CostMeter::new(&config.metering)),
        readiness_targets,
        storage,
    }))
}
