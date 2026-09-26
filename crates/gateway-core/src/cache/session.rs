//! Session cache facade over an optional backend.

use std::time::Duration;

use bytes::Bytes;

use super::DynCacheBackend;

/// General-purpose session cache (`get`/`set`/`delete`/`clear` on [`Bytes`]).
///
/// Wraps the optional `session` cache instance. When no backend is configured
/// every operation is a no-op ([`get`](SessionCache::get) returns `None`,
/// [`delete`](SessionCache::delete) returns `false`), satisfying the spec's
/// "session instance absent → disabled" fallback at the type level. With a
/// backend, operation errors are logged with `tracing::warn!` and degrade to
/// a neutral result (miss / no-op) — mirroring the cache layer's
/// warn-and-miss style, so a backend outage never fails the request.
#[derive(Debug, Clone, Default)]
pub struct SessionCache {
    backend: Option<DynCacheBackend>,
}

impl SessionCache {
    /// Wrap an optional backend (typically `CacheInstances::session()`).
    pub fn new(backend: Option<DynCacheBackend>) -> Self {
        Self { backend }
    }

    /// Whether a backend is configured (`false` = all operations are no-ops).
    pub fn enabled(&self) -> bool {
        self.backend.is_some()
    }

    /// Retrieve a value by key; `None` on miss, error, or when disabled.
    pub async fn get(&self, key: &str) -> Option<Bytes> {
        let backend = self.backend.as_ref()?;
        match backend.get(key).await {
            Ok(value) => value,
            Err(err) => {
                tracing::warn!("session cache get failed for key '{key}': {err}");
                None
            }
        }
    }

    /// Store a value with an optional TTL; no-op when disabled.
    pub async fn set(&self, key: &str, value: Bytes, ttl: Option<Duration>) {
        let Some(backend) = self.backend.as_ref() else {
            return;
        };
        if let Err(err) = backend.set(key, value, ttl).await {
            tracing::warn!("session cache set failed for key '{key}': {err}");
        }
    }

    /// Delete a key, returning whether it existed; `false` when disabled
    /// or on error.
    pub async fn delete(&self, key: &str) -> bool {
        let Some(backend) = self.backend.as_ref() else {
            return false;
        };
        match backend.delete(key).await {
            Ok(existed) => existed,
            Err(err) => {
                tracing::warn!("session cache delete failed for key '{key}': {err}");
                false
            }
        }
    }

    /// Remove all entries; no-op when disabled or on error.
    pub async fn clear(&self) {
        let Some(backend) = self.backend.as_ref() else {
            return;
        };
        if let Err(err) = backend.clear().await {
            tracing::warn!("session cache clear failed: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::{CacheFactory, CacheInstanceConfig};

    async fn memory_backend(ttl_seconds: u64) -> DynCacheBackend {
        let config = CacheInstanceConfig {
            backend: "memory".to_string(),
            ttl_seconds,
            ..Default::default()
        };
        CacheFactory::create(&config).await.expect("memory backend")
    }

    #[tokio::test]
    async fn disabled_session_cache_is_noop() {
        let cache = SessionCache::new(None);
        assert!(!cache.enabled());

        assert!(cache.get("k").await.is_none());
        cache.set("k", Bytes::from("v"), None).await;
        assert!(!cache.delete("k").await);
        cache.clear().await;

        assert!(!SessionCache::default().enabled());
    }

    #[tokio::test]
    async fn memory_backend_roundtrip() {
        let cache = SessionCache::new(Some(memory_backend(0).await));
        assert!(cache.enabled());

        assert!(cache.get("k").await.is_none());
        cache.set("k", Bytes::from("v"), None).await;
        assert_eq!(cache.get("k").await, Some(Bytes::from("v")));

        assert!(cache.delete("k").await);
        assert!(cache.get("k").await.is_none());

        cache.set("k2", Bytes::from("v2"), None).await;
        cache.clear().await;
        assert!(cache.get("k2").await.is_none());
    }

    #[tokio::test]
    async fn ttl_expiry_misses_after_deadline() {
        let cache = SessionCache::new(Some(memory_backend(1).await));

        cache.set("k", Bytes::from("v"), None).await;
        assert!(cache.get("k").await.is_some());

        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert!(cache.get("k").await.is_none());
    }
}
