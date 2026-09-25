use std::sync::Arc;

use gateway_config::schema::GatewayConfig;
use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, KeyRateLimiter, ProviderRateLimiter};
use gateway_core::router::Router;
use gateway_core::storage::StorageBackend;
use gateway_core::telemetry::GatewayInstruments;
use gateway_events::{EventBus, PluginManager, PluginRegistry, SubscriptionStore};

pub mod handlers;
pub mod middleware;
#[cfg(feature = "openapi")]
pub mod openapi;
pub mod router;
pub mod startup;
pub mod ui;

/// Shared application state for the gateway API
pub struct AppState {
    /// The request router that dispatches to providers
    pub router: Arc<Router>,
    /// Per-provider rate limiter
    pub rate_limiter: Arc<ProviderRateLimiter>,
    /// Per-key rate limiter
    pub key_rate_limiter: Arc<KeyRateLimiter>,
    /// Response cache
    pub cache: Arc<ChatCache>,
    /// API key auth validator
    pub auth: Arc<AuthValidator>,
    /// Cost / token usage meter
    pub cost_meter: Arc<CostMeter>,
    /// OpenTelemetry instruments for recording metrics
    pub instruments: Arc<GatewayInstruments>,
    /// Provider readiness targets: (name, base_url, api_key)
    pub readiness_targets: Vec<(String, String, String)>,
    /// Storage/persistence backend
    pub storage: Option<Arc<dyn StorageBackend>>,
    /// Dynamic auth manager (config + SQLite keys)
    pub auth_manager: Option<Arc<gateway_core::auth::AuthManager>>,
    /// Key store for secure API key lifecycle (hashing, generation, validation)
    pub key_store: Option<Arc<gateway_core::key_store::KeyStore>>,
    /// JWT session token manager
    pub jwt: Option<Arc<gateway_core::auth::jwt::JwtManager>>,
    /// Usage telemetry tracker (anonymized, aggregated)
    pub usage_telemetry: Arc<gateway_core::usage_telemetry::UsageTelemetry>,
    /// Internal event bus for gateway events
    pub event_bus: EventBus,
    /// Plugin manager for event-driven plugins
    pub plugin_manager: Arc<PluginManager>,
    /// Plugin registry for priority-ordered dispatch
    pub plugin_registry: Arc<PluginRegistry>,
    /// Webhook subscription store
    pub subscription_store: Arc<SubscriptionStore>,
    /// Whether password-based login is disabled (SSO enabled)
    pub password_auth_disabled: bool,
    /// Gateway configuration
    pub config: GatewayConfig,
}
