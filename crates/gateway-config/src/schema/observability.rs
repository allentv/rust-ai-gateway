use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::default_true;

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

    /// Named cache instances for per-subsystem backends.
    ///
    /// Reserved names: `response`, `rate_limit`, `session`. When an instance
    /// is present it is used wholesale for that subsystem (the flat fields
    /// above only apply to `response` when no `response` instance is defined).
    #[serde(default)]
    pub instances: HashMap<String, CacheInstanceConfig>,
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
            instances: HashMap::new(),
        }
    }
}

/// Configuration for a single named cache instance (`cache.instances.<name>`).
///
/// Each instance selects its own backend and tuning. See [`CacheConfig`] for
/// the meaning of the individual fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheInstanceConfig {
    /// Backend type: `"memory"` (default), `"redis"`, or `"valkey"`.
    #[serde(default = "default_backend")]
    pub backend: String,

    /// Whether the instance is active. Disabled instances are treated as
    /// unconfigured (`rate_limit`/`session`) or a disabled no-op (`response`).
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Time-to-live in seconds. `0` means no expiry.
    #[serde(default)]
    pub ttl_seconds: u64,

    /// Maximum number of entries (in-memory) or maximum weight.
    #[serde(default = "default_max_size")]
    pub max_size: u64,

    /// Backend connection URL (required for redis/valkey backends).
    pub url: Option<String>,

    /// Backend password (supports `${ENV_VAR}` substitution).
    pub password: Option<String>,

    /// Backend database number (default 0).
    #[serde(default)]
    pub database: u32,

    /// Connection pool size (default 5).
    #[serde(default = "default_pool_size")]
    pub pool_size: u32,

    /// Key prefix for namespacing entries in a shared backend.
    #[serde(default)]
    pub key_prefix: String,
}

impl Default for CacheInstanceConfig {
    fn default() -> Self {
        Self {
            backend: default_backend(),
            enabled: true,
            ttl_seconds: 0,
            max_size: default_max_size(),
            url: None,
            password: None,
            database: 0,
            pool_size: default_pool_size(),
            key_prefix: String::new(),
        }
    }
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

/// Alerting configuration for anomaly detection (cost spikes, error rates).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertingConfig {
    /// Enable alerting (default: false).
    #[serde(default)]
    pub enabled: bool,
    /// Cost spike threshold as a percent of the baseline window (default: 200
    /// = 2× baseline). Must be greater than 100 when alerting is enabled.
    #[serde(default = "default_cost_spike_percent")]
    pub cost_spike_percent: u32,
    /// Error rate threshold percent (default: 10). Must be 1..=100 when
    /// alerting is enabled.
    #[serde(default = "default_error_rate_percent")]
    pub error_rate_percent: u32,
    /// Evaluation window in seconds (default: 300).
    #[serde(default = "default_alerting_window_secs")]
    pub window_secs: u64,
    /// Minimum requests in the window before alerting (default: 20).
    #[serde(default = "default_min_requests")]
    pub min_requests: u32,
    /// Webhook URL for alert delivery. Supports `${ENV_VAR}` substitution.
    pub webhook_url: Option<String>,
}

impl Default for AlertingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cost_spike_percent: default_cost_spike_percent(),
            error_rate_percent: default_error_rate_percent(),
            window_secs: default_alerting_window_secs(),
            min_requests: default_min_requests(),
            webhook_url: None,
        }
    }
}

fn default_cost_spike_percent() -> u32 {
    200
}

fn default_error_rate_percent() -> u32 {
    10
}

fn default_alerting_window_secs() -> u64 {
    300
}

fn default_min_requests() -> u32 {
    20
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── CacheConfig ────────────────────────────────────────────────

    #[test]
    fn cache_config_defaults() {
        let cfg = CacheConfig::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.backend, "memory");
        assert_eq!(cfg.ttl_seconds, 3600);
        assert_eq!(cfg.max_size, 10_000);
        assert!(cfg.url.is_none());
        assert!(cfg.password.is_none());
        assert_eq!(cfg.database, 0);
        assert_eq!(cfg.pool_size, 5);
        assert_eq!(cfg.key_prefix, "chat:");
    }

    #[test]
    fn cache_config_serde_roundtrip() {
        let cfg = CacheConfig {
            enabled: false,
            backend: "redis".into(),
            ttl_seconds: 600,
            max_size: 50_000,
            url: Some("redis://localhost:6379".into()),
            password: None,
            database: 1,
            pool_size: 10,
            key_prefix: "prefix:".into(),
            instances: HashMap::new(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: CacheConfig = serde_json::from_str(&json).unwrap();
        assert!(!decoded.enabled);
        assert_eq!(decoded.backend, "redis");
        assert_eq!(decoded.ttl_seconds, 600);
        assert_eq!(decoded.url.unwrap(), "redis://localhost:6379");
    }

    // ── TelemetryConfig ────────────────────────────────────────────

    #[test]
    fn telemetry_config_defaults() {
        let cfg = TelemetryConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.endpoint.is_none());
        assert_eq!(cfg.service_name, "ai-gateway");
        assert_eq!(cfg.protocol, "grpc");
        assert!(cfg.headers.is_empty());
    }

    #[test]
    fn telemetry_config_serde_roundtrip() {
        let cfg = TelemetryConfig {
            enabled: true,
            endpoint: Some("https://otel.example.com".into()),
            service_name: "my-gateway".into(),
            protocol: "http".into(),
            headers: HashMap::from([("x-api-key".into(), "secret".into())]),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: TelemetryConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.enabled);
        assert_eq!(decoded.protocol, "http");
        assert_eq!(decoded.headers["x-api-key"], "secret");
    }

    // ── MeteringConfig ─────────────────────────────────────────────

    #[test]
    fn metering_config_defaults() {
        let cfg = MeteringConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.metrics.is_empty());
    }

    #[test]
    fn metric_type_serde() {
        let json = r#""request_count""#;
        let m: MetricType = serde_json::from_str(json).unwrap();
        assert_eq!(m, MetricType::RequestCount);

        let json = r#""token_usage""#;
        let m: MetricType = serde_json::from_str(json).unwrap();
        assert_eq!(m, MetricType::TokenUsage);

        let json = r#""cost_estimate""#;
        let m: MetricType = serde_json::from_str(json).unwrap();
        assert_eq!(m, MetricType::CostEstimate);
    }

    // ── UsageTelemetryConfig ───────────────────────────────────────

    #[test]
    fn usage_telemetry_config_defaults() {
        let cfg = UsageTelemetryConfig::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.flush_interval_secs, 60);
        assert_eq!(cfg.retention_days, 90);
        assert!(cfg.features.is_empty());
        assert!(!cfg.vendor_endpoint.enabled);
    }

    #[test]
    fn usage_telemetry_config_serde_roundtrip() {
        let cfg = UsageTelemetryConfig {
            enabled: false,
            flush_interval_secs: 120,
            retention_days: 30,
            features: vec![FeatureTrackingConfig {
                name: "new-ui".into(),
                track_usage: true,
                track_adoption: true,
            }],
            vendor_endpoint: VendorEndpointConfig {
                enabled: true,
                url: Some("https://telemetry.example.com".into()),
                api_key: Some("key".into()),
            },
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: UsageTelemetryConfig = serde_json::from_str(&json).unwrap();
        assert!(!decoded.enabled);
        assert_eq!(decoded.flush_interval_secs, 120);
        assert_eq!(decoded.features[0].name, "new-ui");
        assert!(decoded.vendor_endpoint.enabled);
    }

    // ── StorageConfig ──────────────────────────────────────────────

    #[test]
    fn storage_config_defaults() {
        let cfg = StorageConfig::default();
        assert_eq!(cfg.backend, "sqlite");
        assert!(cfg.database_url.is_none());
        assert_eq!(cfg.database_path, "gateway.db");
        assert_eq!(cfg.max_connections, 5);
    }

    #[test]
    fn storage_config_serde_roundtrip() {
        let cfg = StorageConfig {
            backend: "postgres".into(),
            database_url: Some("postgresql://localhost/gw".into()),
            database_path: "unused".into(),
            max_connections: 20,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: StorageConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.backend, "postgres");
        assert_eq!(decoded.max_connections, 20);
    }

    #[test]
    fn storage_config_partial_json_uses_defaults() {
        let json = r#"{"backend": "mysql"}"#;
        let cfg: StorageConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.backend, "mysql");
        assert_eq!(cfg.max_connections, 5); // default
        assert_eq!(cfg.database_path, "gateway.db"); // default
    }

    // ── CacheInstanceConfig ────────────────────────────────────────

    #[test]
    fn cache_instance_config_defaults() {
        let cfg = CacheInstanceConfig::default();
        assert_eq!(cfg.backend, "memory");
        assert!(cfg.enabled);
        assert_eq!(cfg.ttl_seconds, 0);
        assert_eq!(cfg.max_size, 10_000);
        assert!(cfg.url.is_none());
        assert!(cfg.password.is_none());
        assert_eq!(cfg.database, 0);
        assert_eq!(cfg.pool_size, 5);
        assert_eq!(cfg.key_prefix, "");
    }

    #[test]
    fn cache_config_flat_only_yaml_instances_empty() {
        let yaml = r#"
enabled: true
backend: "redis"
ttl_seconds: 600
max_size: 50000
url: "redis://localhost:6379"
database: 2
pool_size: 8
key_prefix: "flat:"
"#;
        let cfg: CacheConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(cfg.instances.is_empty());
        // Flat values parse unchanged.
        assert!(cfg.enabled);
        assert_eq!(cfg.backend, "redis");
        assert_eq!(cfg.ttl_seconds, 600);
        assert_eq!(cfg.max_size, 50_000);
        assert_eq!(cfg.url.as_deref(), Some("redis://localhost:6379"));
        assert_eq!(cfg.database, 2);
        assert_eq!(cfg.pool_size, 8);
        assert_eq!(cfg.key_prefix, "flat:");
    }

    #[test]
    fn cache_config_instances_yaml_round_trip() {
        let yaml = r#"
enabled: true
ttl_seconds: 3600
instances:
  response:
    backend: "memory"
    ttl_seconds: 120
    max_size: 1000
    key_prefix: "resp:"
  rate_limit:
    backend: "redis"
    url: "redis://localhost:6379"
    password: "secret"
    database: 3
    pool_size: 10
    enabled: false
    ttl_seconds: 45
    max_size: 500
    key_prefix: "rl:"
"#;
        let cfg: CacheConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.instances.len(), 2);

        let resp = &cfg.instances["response"];
        assert_eq!(resp.backend, "memory");
        assert!(resp.enabled); // default
        assert_eq!(resp.ttl_seconds, 120);
        assert_eq!(resp.max_size, 1000);
        assert_eq!(resp.key_prefix, "resp:");
        assert!(resp.url.is_none());
        assert_eq!(resp.pool_size, 5); // default

        let rl = &cfg.instances["rate_limit"];
        assert_eq!(rl.backend, "redis");
        assert!(!rl.enabled);
        assert_eq!(rl.ttl_seconds, 45);
        assert_eq!(rl.max_size, 500);
        assert_eq!(rl.url.as_deref(), Some("redis://localhost:6379"));
        assert_eq!(rl.password.as_deref(), Some("secret"));
        assert_eq!(rl.database, 3);
        assert_eq!(rl.pool_size, 10);
        assert_eq!(rl.key_prefix, "rl:");

        // Round-trip preserves every per-instance field.
        let serialized = serde_yaml::to_string(&cfg).unwrap();
        let decoded: CacheConfig = serde_yaml::from_str(&serialized).unwrap();
        assert_eq!(decoded.instances.len(), 2);
        assert_eq!(decoded.instances["response"].ttl_seconds, 120);
        assert_eq!(decoded.instances["response"].max_size, 1000);
        assert_eq!(
            decoded.instances["rate_limit"].url.as_deref(),
            Some("redis://localhost:6379")
        );
        assert!(!decoded.instances["rate_limit"].enabled);
        assert_eq!(decoded.instances["rate_limit"].key_prefix, "rl:");
    }

    // ── AlertingConfig ─────────────────────────────────────────────

    #[test]
    fn alerting_config_defaults() {
        let cfg = AlertingConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.cost_spike_percent, 200);
        assert_eq!(cfg.error_rate_percent, 10);
        assert_eq!(cfg.window_secs, 300);
        assert_eq!(cfg.min_requests, 20);
        assert!(cfg.webhook_url.is_none());
    }

    #[test]
    fn alerting_config_partial_json_uses_defaults() {
        let json = r#"{"enabled": true, "webhook_url": "https://hooks.example.com/alerts"}"#;
        let cfg: AlertingConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.cost_spike_percent, 200); // default
        assert_eq!(cfg.error_rate_percent, 10); // default
        assert_eq!(cfg.window_secs, 300); // default
        assert_eq!(cfg.min_requests, 20); // default
        assert_eq!(
            cfg.webhook_url.as_deref(),
            Some("https://hooks.example.com/alerts")
        );
    }

    #[test]
    fn alerting_config_serde_roundtrip() {
        let cfg = AlertingConfig {
            enabled: true,
            cost_spike_percent: 300,
            error_rate_percent: 25,
            window_secs: 600,
            min_requests: 50,
            webhook_url: Some("https://hooks.example.com/alerts".into()),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: AlertingConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.enabled);
        assert_eq!(decoded.cost_spike_percent, 300);
        assert_eq!(decoded.error_rate_percent, 25);
        assert_eq!(decoded.window_secs, 600);
        assert_eq!(decoded.min_requests, 50);
        assert_eq!(
            decoded.webhook_url.as_deref(),
            Some("https://hooks.example.com/alerts")
        );
    }
}
