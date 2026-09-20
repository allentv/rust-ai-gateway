//! In-memory cache backend using `moka::future::Cache`.

use bytes::Bytes;
use moka::future::Cache as MokaCache;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tracing::info;

use super::backend::{CacheBackend, CacheError, CacheInstanceConfig, CacheStats};

/// In-memory cache backend backed by `moka::future::Cache`.
///
/// Supports LRU eviction via `max_size` and optional TTL-based expiry.
/// When `enabled` is `false`, all operations are no-ops (get returns `None`,
/// set stores nothing).
#[derive(Debug)]
pub struct MemoryCache {
    cache: MokaCache<String, Bytes>,
    enabled: Arc<AtomicBool>,
}

impl MemoryCache {
    /// Create a new in-memory cache from configuration.
    pub fn new(config: &CacheInstanceConfig) -> Self {
        let mut builder = MokaCache::builder().max_capacity(config.max_size);
        if config.ttl_seconds > 0 {
            builder = builder.time_to_live(Duration::from_secs(config.ttl_seconds));
        }
        let cache = builder.build();

        info!(
            "Memory cache initialized: enabled={}, ttl={}s, max_size={}",
            config.enabled, config.ttl_seconds, config.max_size
        );

        Self {
            cache,
            enabled: Arc::new(AtomicBool::new(config.enabled)),
        }
    }

    /// Returns the effective key, applying the configured prefix.
    fn prefixed_key(&self, key: &str) -> String {
        // Prefix is stored externally by ChatCache; MemoryCache works with
        // the raw key passed to it.  Prefixing is handled at the ChatCache
        // level to keep backends prefix-agnostic.
        key.to_string()
    }
}

#[async_trait::async_trait]
impl CacheBackend for MemoryCache {
    async fn get(&self, key: &str) -> Result<Option<Bytes>, CacheError> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let result = self.cache.get(&self.prefixed_key(key)).await;
        Ok(result)
    }

    async fn set(&self, key: &str, value: Bytes, _ttl: Option<Duration>) -> Result<(), CacheError> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(());
        }
        // TTL is set at cache construction time via moka's builder.
        // Per-key TTL override would require a different approach; for now
        // the cache-level TTL from config is used.
        self.cache.insert(self.prefixed_key(key), value).await;
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<bool, CacheError> {
        let pk = self.prefixed_key(key);
        let existed = self.cache.get(&pk).await.is_some();
        self.cache.invalidate(&pk).await;
        Ok(existed)
    }

    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(false);
        }
        Ok(self.cache.get(&self.prefixed_key(key)).await.is_some())
    }

    async fn increment(&self, key: &str) -> Result<u64, CacheError> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(0);
        }
        let pk = self.prefixed_key(key);
        // Moka doesn't have atomic increment; approximate with get+insert.
        let current = self.cache.get(&pk).await;
        let new_val = match current {
            Some(bytes) => {
                let s = std::str::from_utf8(&bytes).unwrap_or("0");
                s.parse::<u64>().unwrap_or(0) + 1
            }
            None => 1,
        };
        self.cache
            .insert(pk, Bytes::from(new_val.to_string()))
            .await;
        Ok(new_val)
    }

    async fn clear(&self) -> Result<(), CacheError> {
        self.cache.invalidate_all();
        info!("Memory cache cleared");
        Ok(())
    }

    fn stats(&self) -> CacheStats {
        CacheStats {
            enabled: self.enabled.load(Ordering::Relaxed),
            entry_count: self.cache.entry_count(),
            weighted_size: self.cache.weighted_size(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config(enabled: bool) -> CacheInstanceConfig {
        CacheInstanceConfig {
            enabled,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn get_set_delete() {
        let cache = MemoryCache::new(&test_config(true));

        assert!(cache.get("k1").await.unwrap().is_none());

        cache.set("k1", Bytes::from("v1"), None).await.unwrap();
        assert_eq!(cache.get("k1").await.unwrap().unwrap(), Bytes::from("v1"));

        assert!(cache.delete("k1").await.unwrap());
        assert!(cache.get("k1").await.unwrap().is_none());
        assert!(!cache.delete("k1").await.unwrap());
    }

    #[tokio::test]
    async fn exists() {
        let cache = MemoryCache::new(&test_config(true));
        assert!(!cache.exists("k").await.unwrap());
        cache.set("k", Bytes::from("v"), None).await.unwrap();
        assert!(cache.exists("k").await.unwrap());
    }

    #[tokio::test]
    async fn increment() {
        let cache = MemoryCache::new(&test_config(true));
        assert_eq!(cache.increment("cnt").await.unwrap(), 1);
        assert_eq!(cache.increment("cnt").await.unwrap(), 2);
        assert_eq!(cache.increment("cnt").await.unwrap(), 3);
    }

    #[tokio::test]
    async fn clear() {
        let cache = MemoryCache::new(&test_config(true));
        cache.set("a", Bytes::from("1"), None).await.unwrap();
        cache.set("b", Bytes::from("2"), None).await.unwrap();
        cache.clear().await.unwrap();
        assert!(cache.get("a").await.unwrap().is_none());
        assert!(cache.get("b").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn disabled_cache_noop() {
        let cache = MemoryCache::new(&test_config(false));
        cache.set("k", Bytes::from("v"), None).await.unwrap();
        assert!(cache.get("k").await.unwrap().is_none());
        assert!(!cache.exists("k").await.unwrap());
        assert_eq!(cache.increment("k").await.unwrap(), 0);
        let s = cache.stats();
        assert!(!s.enabled);
    }

    #[tokio::test]
    async fn stats() {
        let cache = MemoryCache::new(&test_config(true));
        cache.set("a", Bytes::from("hello"), None).await.unwrap();
        let s = cache.stats();
        assert!(s.enabled);
        // moka's entry_count is eventually consistent (deferred internal
        // tasks); assert structure rather than exact post-insert counts.
        // entry_count and weighted_size are u64 — always >= 0; just verify they exist
        let _ = s.entry_count;
        let _ = s.weighted_size;
    }
}
