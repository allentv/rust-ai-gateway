use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Top-level gateway configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConfig {
    pub server: ServerConfig,
    pub providers: HashMap<String, ProviderConfig>,
    pub routing: RoutingConfig,
    #[serde(default)]
    pub cache: CacheConfig,
    #[serde(default)]
    pub telemetry: TelemetryConfig,
    #[serde(default)]
    pub metering: MeteringConfig,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub usage_telemetry: UsageTelemetryConfig,
    #[serde(default)]
    pub events: EventConfig,
}

/// Server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_workers")]
    pub workers: usize,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    8080
}

fn default_workers() -> usize {
    num_cpus().unwrap_or(4)
}

fn num_cpus() -> Option<usize> {
    std::thread::available_parallelism().ok().map(|n| n.get())
}

/// Provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub api_key: String,
    pub base_url: String,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub rate_limit: Option<RateLimitConfig>,
}

/// Rate limiting configuration for a provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub requests_per_minute: Option<u32>,
    pub tokens_per_minute: Option<u32>,
}

/// Password-based authentication configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordAuthConfig {
    /// Session expiry in hours (default: 24).
    #[serde(default = "default_session_expiry_hours")]
    pub session_expiry_hours: u64,
    /// bcrypt cost factor (default: 12).
    #[serde(default = "default_bcrypt_cost")]
    pub bcrypt_cost: u32,
    /// Invitation expiry in days (default: 7).
    #[serde(default = "default_invitation_expiry_days")]
    pub invitation_expiry_days: u32,
}

impl Default for PasswordAuthConfig {
    fn default() -> Self {
        Self {
            session_expiry_hours: default_session_expiry_hours(),
            bcrypt_cost: default_bcrypt_cost(),
            invitation_expiry_days: default_invitation_expiry_days(),
        }
    }
}

fn default_session_expiry_hours() -> u64 {
    24
}

fn default_bcrypt_cost() -> u32 {
    12
}

fn default_invitation_expiry_days() -> u32 {
    7
}

/// SSO configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoConfig {
    /// Enable SSO login. When true, password login is disabled.
    #[serde(default)]
    pub enabled: bool,
    /// OIDC issuer URL for token validation.
    pub issuer_url: Option<String>,
    /// OIDC client ID.
    pub client_id: Option<String>,
}

/// Authentication configuration: API key validation for incoming requests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    /// Accepted API keys. Empty list means open mode (any key accepted).
    #[serde(default)]
    pub api_keys: Vec<String>,
    /// Reject requests without a key when true.
    #[serde(default = "default_auth_required")]
    pub required: bool,
    /// Optional per-key request rate limit.
    #[serde(default)]
    pub rate_limit: Option<RateLimitConfig>,
    /// Password-based authentication settings.
    #[serde(default)]
    pub password: Option<PasswordAuthConfig>,
    /// SSO/OIDC configuration.
    #[serde(default)]
    pub sso: Option<SsoConfig>,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            api_keys: Vec::new(),
            required: default_auth_required(),
            rate_limit: None,
            password: Some(PasswordAuthConfig::default()),
            sso: None,
        }
    }
}

fn default_auth_required() -> bool {
    false
}

/// Routing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    pub default_provider: String,
    #[serde(default)]
    pub fallback_providers: Vec<String>,
}

/// Cache configuration
///
/// Supports pluggable backends: `memory` (default, moka) or `redis`/`valkey`.
/// The `backend` field selects the implementation; the remaining fields are
/// backend-specific options applied to whichever backend is chosen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// Whether caching is enabled. Disabled caches are no-ops.
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Backend type: `"memory"` (default), `"redis"`, or `"valkey"`.
    #[serde(default = "default_backend")]
    pub backend: String,

    /// Time-to-live in seconds. `0` means no expiry.
    #[serde(default = "default_ttl")]
    pub ttl_seconds: u64,

    /// Maximum number of entries (in-memory) or maximum weight.
    #[serde(default = "default_max_size")]
    pub max_size: u64,

    /// Redis/Valkey connection URL (required for redis/valkey backends).
    /// Supports `${ENV_VAR}` substitution for sensitive values.
    pub url: Option<String>,

    /// Redis password (supports `${ENV_VAR}` substitution).
    pub password: Option<String>,

    /// Redis database number (default 0).
    #[serde(default)]
    pub database: u32,

    /// Redis connection pool size (default 5).
    #[serde(default = "default_pool_size")]
    pub pool_size: u32,

    /// Key prefix for namespacing entries in a shared backend.
    #[serde(default)]
    pub key_prefix: String,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            backend: default_backend(),
            ttl_seconds: default_ttl(),
            max_size: default_max_size(),
            url: None,
            password: None,
            database: 0,
            pool_size: default_pool_size(),
            key_prefix: "chat:".into(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_backend() -> String {
    "memory".to_string()
}

fn default_ttl() -> u64 {
    3600
}

fn default_max_size() -> u64 {
    10_000
}

fn default_pool_size() -> u32 {
    5
}

/// Telemetry configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default = "default_service_name")]
    pub service_name: String,

    /// OTLP transport protocol: `"grpc"` (default) or `"http"`.
    #[serde(default = "default_protocol")]
    pub protocol: String,

    /// Extra headers sent with every OTLP export request.
    /// Supports `${ENV_VAR}` substitution for sensitive values.
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: None,
            service_name: default_service_name(),
            protocol: default_protocol(),
            headers: HashMap::new(),
        }
    }
}

fn default_protocol() -> String {
    "grpc".to_string()
}

fn default_service_name() -> String {
    "ai-gateway".to_string()
}

/// Metering configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeteringConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub metrics: Vec<MetricType>,
}

/// Supported metric types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricType {
    RequestCount,
    TokenUsage,
    CostEstimate,
}

/// Usage telemetry configuration — opt-in anonymized usage reporting.
///
/// Enabled by default. Aggregates feature and provider usage in memory and
/// exposes stats via `/v1/usage/stats`. Future storage backends (Postgres,
/// ClickHouse, S3, OTLP) are additive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageTelemetryConfig {
    /// Enable usage telemetry collection (default: `true`).
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// How often to flush aggregated stats to storage (seconds, default 60).
    #[serde(default = "default_flush_interval")]
    pub flush_interval_secs: u64,

    /// Retention days for daily aggregates (default: 90).
    #[serde(default = "default_retention_days")]
    pub retention_days: u32,

    /// Feature flags to track adoption for.
    #[serde(default)]
    pub features: Vec<FeatureTrackingConfig>,

    /// Vendor endpoint configuration for sending anonymized telemetry.
    #[serde(default)]
    pub vendor_endpoint: VendorEndpointConfig,
}

impl Default for UsageTelemetryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            flush_interval_secs: default_flush_interval(),
            retention_days: default_retention_days(),
            features: Vec::new(),
            vendor_endpoint: VendorEndpointConfig::default(),
        }
    }
}

/// Vendor endpoint for sending anonymized usage telemetry.
///
/// When `enabled` is true and `url` is set, the gateway periodically POSTs
/// aggregated usage stats to this endpoint. The `api_key` is sent as a
/// `Bearer` token in the `Authorization` header.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VendorEndpointConfig {
    /// Enable sending telemetry to the vendor endpoint (default: `false`).
    #[serde(default)]
    pub enabled: bool,

    /// URL to POST usage stats to. Supports `${ENV_VAR}` substitution.
    #[serde(default)]
    pub url: Option<String>,

    /// API key for the vendor endpoint. Supports `${ENV_VAR}` substitution.
    #[serde(default)]
    pub api_key: Option<String>,
}

fn default_flush_interval() -> u64 {
    60
}

fn default_retention_days() -> u32 {
    90
}

/// A feature flag to track usage/adoption for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureTrackingConfig {
    /// Feature flag name.
    pub name: String,
    /// Track request-level usage for this feature.
    #[serde(default = "default_true")]
    pub track_usage: bool,
    /// Track adoption rate (% of users using the feature).
    #[serde(default)]
    pub track_adoption: bool,
}

/// Storage/persistence configuration
///
/// Supports pluggable backends: `sqlite` (default, embedded), `postgres`, or `mysql`.
/// The `backend` field selects the implementation; the remaining fields are
/// backend-specific options applied to whichever backend is chosen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Backend type: `"sqlite"` (default), `"postgres"`, or `"mysql"`.
    #[serde(default = "default_storage_backend")]
    pub backend: String,

    /// Connection URL for postgres/mysql backends. Supports `${ENV_VAR}` substitution.
    pub database_url: Option<String>,

    /// File path for SQLite database (default `"gateway.db"`).
    #[serde(default = "default_database_path")]
    pub database_path: String,

    /// Maximum number of connections in the pool (default 5).
    #[serde(default = "default_storage_max_connections")]
    pub max_connections: u32,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            backend: default_storage_backend(),
            database_url: None,
            database_path: default_database_path(),
            max_connections: default_storage_max_connections(),
        }
    }
}

fn default_storage_backend() -> String {
    "sqlite".to_string()
}

fn default_database_path() -> String {
    "gateway.db".to_string()
}

fn default_storage_max_connections() -> u32 {
    5
}

/// Event system configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventConfig {
    /// Enable the internal event bus
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Maximum events buffered in the broadcast channel
    #[serde(default = "default_event_capacity")]
    pub capacity: usize,
    /// Webhook subscriptions for external event delivery
    #[serde(default)]
    pub webhooks: Vec<WebhookConfig>,
    /// SSE endpoint configuration
    #[serde(default)]
    pub sse: SseConfig,
    /// WebSocket endpoint configuration
    #[serde(default)]
    pub websocket: WebSocketConfig,
    /// Plugin configurations
    #[serde(default)]
    pub plugins: Vec<PluginConfig>,
}

impl Default for EventConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            capacity: 1024,
            webhooks: Vec::new(),
            sse: SseConfig::default(),
            websocket: WebSocketConfig::default(),
            plugins: Vec::new(),
        }
    }
}

fn default_event_capacity() -> usize {
    1024
}

/// External webhook subscription configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    #[serde(default)]
    pub auth: WebhookAuthConfig,
    #[serde(default)]
    pub retry: WebhookRetryConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebhookAuthConfig {
    #[serde(default = "default_webhook_auth_type")]
    pub auth_type: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub secret: String,
}

fn default_webhook_auth_type() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookRetryConfig {
    #[serde(default = "default_max_attempts")]
    pub max_attempts: u32,
    #[serde(default = "default_backoff")]
    pub backoff: String,
}

impl Default for WebhookRetryConfig {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            backoff: "exponential".to_string(),
        }
    }
}

fn default_max_attempts() -> u32 {
    3
}

fn default_backoff() -> String {
    "exponential".to_string()
}

/// SSE endpoint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SseConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_sse_path")]
    pub path: String,
    #[serde(default = "default_sse_rate_limit")]
    pub rate_limit_per_minute: u32,
}

impl Default for SseConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: "/events/stream".to_string(),
            rate_limit_per_minute: 100,
        }
    }
}

fn default_sse_path() -> String {
    "/events/stream".to_string()
}

fn default_sse_rate_limit() -> u32 {
    100
}

/// WebSocket endpoint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSocketConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_ws_path")]
    pub path: String,
    #[serde(default = "default_ws_max_conn")]
    pub max_connections: u32,
}

impl Default for WebSocketConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: "/events/ws".to_string(),
            max_connections: 100,
        }
    }
}

fn default_ws_path() -> String {
    "/events/ws".to_string()
}

fn default_ws_max_conn() -> u32 {
    100
}

/// Plugin configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub subscribe_to: Vec<String>,
    #[serde(default)]
    pub config: serde_json::Value,
}
