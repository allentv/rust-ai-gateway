use std::sync::Arc;

use gateway_config::schema::GatewayConfig;
use gateway_core::cache::{CacheInstances, SessionCache};
use gateway_core::governance::PolicyEngine;
use gateway_core::hot_reload::Rebuildable;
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

/// Shared application state for the gateway API.
///
/// Fields wrapped in [`Rebuildable`] can be atomically swapped by the config
/// watcher without restarting the server. All other fields are set once at
/// startup and never change.
pub struct AppState {
    /// The request router that dispatches to providers (rebuilt on config change)
    pub router: Rebuildable<Router>,
    /// Per-provider rate limiter (rebuilt on config change)
    pub rate_limiter: Rebuildable<ProviderRateLimiter>,
    /// Per-key rate limiter (rebuilt on config change)
    pub key_rate_limiter: Rebuildable<KeyRateLimiter>,
    /// Response cache
    pub cache: Arc<ChatCache>,
    /// Named cache backend instances (`response`, `rate_limit`, `session`)
    /// built once at startup from `cache.instances`
    pub cache_instances: Arc<CacheInstances>,
    /// Session cache — a no-op unless a `session` instance is configured
    pub session: Arc<SessionCache>,
    /// API key auth validator (rebuilt on config change)
    pub auth: Rebuildable<AuthValidator>,
    /// Cost / token usage meter
    pub cost_meter: Arc<CostMeter>,
    /// OpenTelemetry instruments for recording metrics
    pub instruments: Arc<GatewayInstruments>,
    /// Provider readiness targets: (name, base_url, api_key). RwLock-wrapped:
    /// runtime provider CRUD (registry + router swap) updates it in place.
    pub readiness_targets: std::sync::RwLock<Vec<(String, String, String)>>,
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
    /// MCP server/tool registry
    pub mcp_registry: Arc<gateway_core::mcp::McpRegistry>,
    /// Whether MCP is enabled in config (avoids querying registry for injection check)
    pub mcp_config_enabled: bool,
    /// Whether password-based login is disabled (SSO enabled)
    pub password_auth_disabled: bool,
    /// Governance policy engine (builtin or OPA, depending on config)
    pub governance_engine: Option<Arc<dyn PolicyEngine>>,
    /// SSO service (OIDC/SAML validation, group mapping, GBAC) — populated
    /// when `auth.sso.enabled`. Plain Arc: survives config reloads.
    pub sso: Option<Arc<gateway_core::sso::SsoService>>,
    /// Dynamic provider registry for runtime CRUD — seeded from config at
    /// startup. Plain Arc: survives config reloads (reload re-seeds it).
    pub provider_registry: Arc<gateway_core::router::ProviderRegistry>,
    /// Per-key budget/TPM usage tracker — plain Arc so in-flight usage
    /// windows survive config reloads.
    pub key_usage: Arc<gateway_core::key_store::budget::KeyUsageTracker>,
    /// Anomaly alerting engine (cost spikes / error rates) — populated when
    /// `alerting.enabled`. Plain Arc: survives config reloads.
    pub alerting: Option<Arc<gateway_core::alerting::AlertingEngine>>,
    /// Persistent audit log store — populated when `audit.enabled` with the
    /// storage sink. Plain Arc: survives config reloads.
    pub audit_store: Option<Arc<gateway_core::storage::AuditStore>>,
    /// Gateway configuration (rebuilt on config change)
    pub config: GatewayConfig,
}
