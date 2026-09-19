//! Factory for creating cache backends from configuration.

use std::sync::Arc;

use super::backend::{CacheBackend, CacheError, CacheInstanceConfig};

/// Creates [`CacheBackend`] instances from [`CacheInstanceConfig`].
///
/// Supported backend types:
/// - `"memory"` — in-memory LRU cache (always available)
/// - `"redis"` / `"valkey"` — Redis-compatible backend (requires `redis` feature)
///
/// Unknown backend types return [`CacheError::UnsupportedBackend`].
pub struct CacheFactory;

impl CacheFactory {
    /// Build a cache backend from the given configuration.
    pub async fn create(config: &CacheInstanceConfig) -> Result<Arc<dyn CacheBackend>, CacheError> {
        match config.backend.as_str() {
            "memory" => Ok(Arc::new(super::memory::MemoryCache::new(config))),

            #[cfg(feature = "redis")]
            "redis" | "valkey" => {
                let backend = super::redis::RedisCache::new(config).await?;
                Ok(Arc::new(backend))
            }

            #[cfg(not(feature = "redis"))]
            "redis" | "valkey" => Err(CacheError::UnsupportedBackend(format!(
                "backend '{}' requires the 'redis' feature to be enabled",
                config.backend
            ))),

            other => Err(CacheError::UnsupportedBackend(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn creates_memory_backend() {
        let cfg = CacheInstanceConfig {
            backend: "memory".into(),
            ..Default::default()
        };
        let backend = CacheFactory::create(&cfg).await.unwrap();
        let stats = backend.stats();
        assert!(stats.enabled);
    }

    #[tokio::test]
    async fn unsupported_backend_returns_error() {
        let cfg = CacheInstanceConfig {
            backend: "memcached".into(),
            ..Default::default()
        };
        assert!(matches!(
            CacheFactory::create(&cfg).await.unwrap_err(),
            CacheError::UnsupportedBackend(_)
        ));
    }

    #[cfg(feature = "redis")]
    #[tokio::test]
    async fn redis_requires_url() {
        let cfg = CacheInstanceConfig {
            backend: "redis".into(),
            url: None,
            ..Default::default()
        };
        assert!(!matches!(
            CacheFactory::create(&cfg).await.unwrap_err(),
            CacheError::UnsupportedBackend(_)
        ));
    }
}
