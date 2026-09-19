//! Cache backend trait, error types, and configuration.

use bytes::Bytes;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

// ===== CacheBackend trait =====

/// Pluggable cache backend trait.
///
/// All methods are async and return `Result` with [`CacheError`].
/// Implementors must be `Send + Sync` for concurrent access from the
/// Tower middleware layer.
#[async_trait::async_trait]
pub trait CacheBackend: Send + Sync + fmt::Debug {
    /// Retrieve a value by key. Returns `None` on miss or if the entry has expired.
    async fn get(&self, key: &str) -> Result<Option<Bytes>, CacheError>;

    /// Store a value with an optional TTL. `None` TTL means use the backend default.
    async fn set(&self, key: &str, value: Bytes, ttl: Option<Duration>) -> Result<(), CacheError>;

    /// Delete a single key. Returns `true` if the key existed.
    async fn delete(&self, key: &str) -> Result<bool, CacheError>;

    /// Check if a key exists (without retrieving the value).
    async fn exists(&self, key: &str) -> Result<bool, CacheError>;

    /// Atomically increment a counter key by 1. Creates the key with value 1 if absent.
    /// Returns the new value.
    async fn increment(&self, key: &str) -> Result<u64, CacheError>;

    /// Delete all entries in this cache instance.
    async fn clear(&self) -> Result<(), CacheError>;

    /// Return current cache statistics.
    fn stats(&self) -> CacheStats;
}

/// Trait object convenience alias.
pub type DynCacheBackend = Arc<dyn CacheBackend>;

// ===== CacheError =====

/// Errors that can occur during cache operations.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("cache backend not available: {0}")]
    Unavailable(String),

    #[error("unsupported cache backend: {0}")]
    UnsupportedBackend(String),

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("connection error: {0}")]
    Connection(String),

    #[error("cache operation failed: {0}")]
    OperationFailed(String),
}

impl CacheError {
    /// Whether this error is transient and a retry might succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(self, CacheError::Connection(_) | CacheError::Unavailable(_))
    }
}

// ===== CacheStats =====

/// Statistics for a cache instance.
#[derive(Debug, Clone, Default)]
pub struct CacheStats {
    pub enabled: bool,
    pub entry_count: u64,
    pub weighted_size: u64,
}

// ===== CacheInstanceConfig =====

/// Configuration for a single cache instance.
///
/// The `backend` field selects the implementation; remaining fields are
/// backend-specific. Unknown fields are silently ignored so custom backends
/// can embed their own config.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CacheInstanceConfig {
    /// Backend type: `"memory"`, `"redis"`, `"valkey"`, or a custom name.
    #[serde(default = "default_memory_backend")]
    pub backend: String,

    /// Whether this cache instance is enabled. Disabled instances return
    /// misses and store nothing.
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Time-to-live in seconds. `0` means no expiry.
    #[serde(default)]
    pub ttl_seconds: u64,

    /// Maximum number of entries (in-memory) or maximum weight.
    /// Backends that don't support this ignore it.
    #[serde(default = "default_max_size")]
    pub max_size: u64,

    /// Redis/Valkey connection URL (required for redis/valkey backends).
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

impl Default for CacheInstanceConfig {
    fn default() -> Self {
        Self {
            backend: default_memory_backend(),
            enabled: default_true(),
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

fn default_memory_backend() -> String {
    "memory".to_string()
}

fn default_true() -> bool {
    true
}

fn default_max_size() -> u64 {
    10_000
}

fn default_pool_size() -> u32 {
    5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_instance_config_defaults() {
        let cfg = CacheInstanceConfig::default();
        assert_eq!(cfg.backend, "memory");
        assert!(cfg.enabled);
        assert_eq!(cfg.ttl_seconds, 0);
        assert_eq!(cfg.max_size, 10_000);
        assert!(cfg.url.is_none());
        assert_eq!(cfg.key_prefix, "");
    }

    #[test]
    fn cache_instance_config_deserialize_minimal() {
        let yaml = r#"backend: redis
url: "redis://localhost:6379""#;
        let cfg: CacheInstanceConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.backend, "redis");
        assert_eq!(cfg.url.as_deref(), Some("redis://localhost:6379"));
        assert!(cfg.enabled); // default
    }

    #[test]
    fn cache_error_retryable() {
        assert!(CacheError::Connection("refused".into()).is_retryable());
        assert!(CacheError::Unavailable("down".into()).is_retryable());
        assert!(!CacheError::UnsupportedBackend("foo".into()).is_retryable());
        assert!(!CacheError::Serialization("bad json".into()).is_retryable());
    }
}
