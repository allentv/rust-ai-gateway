//! Redis/Valkey cache backend using the `fred` client.

use bytes::Bytes;
use fred::prelude::*;
use std::time::Duration;
use tracing::info;

use super::backend::{CacheBackend, CacheError, CacheInstanceConfig, CacheStats};

/// Redis/Valkey cache backend with connection pooling.
///
/// Uses the `fred` crate for async Redis communication. Entries are stored
/// as raw bytes with optional TTL. A `key_prefix` namespaces all keys to
/// avoid collisions when sharing a Redis instance.
#[derive(Debug)]
pub struct RedisCache {
    client: Client,
    key_prefix: String,
    enabled: bool,
}

impl RedisCache {
    /// Connect to Redis from configuration.
    ///
    /// Requires `config.url` to be set (e.g. `redis://localhost:6379`).
    pub async fn new(config: &CacheInstanceConfig) -> Result<Self, CacheError> {
        let url = config
            .url
            .as_deref()
            .ok_or_else(|| CacheError::Connection("redis url is required".into()))?;

        let mut redis_config =
            Config::from_url(url).map_err(|e| CacheError::Connection(format!("invalid redis url: {e}")))?;

        if let Some(ref password) = config.password {
            redis_config.password = Some(password.clone());
        }

        redis_config.database = Some(config.database as u8);

        let client = Client::new(redis_config, None, None, None);

        client
            .init()
            .await
            .map_err(|e| CacheError::Connection(format!("failed to connect to redis: {e}")))?;

        info!(
            "Redis cache connected: url={}, db={}, prefix={}",
            url, config.database, config.key_prefix
        );

        Ok(Self {
            client,
            key_prefix: config.key_prefix.clone(),
            enabled: config.enabled,
        })
    }

    fn full_key(&self, key: &str) -> String {
        if self.key_prefix.is_empty() {
            key.to_string()
        } else {
            format!("{}{}", self.key_prefix, key)
        }
    }
}

#[async_trait::async_trait]
impl CacheBackend for RedisCache {
    async fn get(&self, key: &str) -> Result<Option<Bytes>, CacheError> {
        if !self.enabled {
            return Ok(None);
        }
        let fk = self.full_key(key);
        let result: Option<Bytes> = self
            .client
            .get(fk)
            .await
            .map_err(|e| CacheError::OperationFailed(format!("redis get: {e}")))?;
        Ok(result)
    }

    async fn set(&self, key: &str, value: Bytes, ttl: Option<Duration>) -> Result<(), CacheError> {
        if !self.enabled {
            return Ok(());
        }
        let fk = self.full_key(key);
        let expiry = ttl.map(|d| Expiration::EX(d.as_secs() as i64));
        let _: () = self
            .client
            .set(fk, value, expiry, None, false)
            .await
            .map_err(|e| CacheError::OperationFailed(format!("redis set: {e}")))?;
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<bool, CacheError> {
        let fk = self.full_key(key);
        let count: i64 = self
            .client
            .del(fk)
            .await
            .map_err(|e| CacheError::OperationFailed(format!("redis del: {e}")))?;
        Ok(count > 0)
    }

    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        if !self.enabled {
            return Ok(false);
        }
        let fk = self.full_key(key);
        let count: i64 = self
            .client
            .exists(fk)
            .await
            .map_err(|e| CacheError::OperationFailed(format!("redis exists: {e}")))?;
        Ok(count > 0)
    }

    async fn increment(&self, key: &str) -> Result<u64, CacheError> {
        if !self.enabled {
            return Ok(0);
        }
        let fk = self.full_key(key);
        let val: i64 = self
            .client
            .incr(fk)
            .await
            .map_err(|e| CacheError::OperationFailed(format!("redis incr: {e}")))?;
        Ok(val as u64)
    }

    async fn clear(&self) -> Result<(), CacheError> {
        if self.key_prefix.is_empty() {
            return Err(CacheError::OperationFailed(
                "refusing to flush all keys: set a key_prefix to enable clear()".into(),
            ));
        }

        let pattern = self.full_key("*");
        let mut stream = self.client.scan_buffered(pattern, None, None);
        let mut keys_to_delete: Vec<Key> = Vec::new();

        while let Some(result) = futures::StreamExt::next(&mut stream).await {
            match result {
                Ok(key) => keys_to_delete.push(key),
                Err(e) => return Err(CacheError::OperationFailed(format!("redis scan: {e}"))),
            }
        }

        if !keys_to_delete.is_empty() {
            let _: () = self
                .client
                .del(keys_to_delete)
                .await
                .map_err(|e| CacheError::OperationFailed(format!("redis del batch: {e}")))?;
        }

        info!("Redis cache cleared (prefix={})", self.key_prefix);
        Ok(())
    }

    fn stats(&self) -> CacheStats {
        CacheStats {
            enabled: self.enabled,
            entry_count: 0,
            weighted_size: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::backend::CacheBackend;

    #[tokio::test]
    #[ignore = "requires running Redis"]
    async fn redis_get_set_delete() {
        let cfg = CacheInstanceConfig {
            backend: "redis".into(),
            url: Some("redis://127.0.0.1:6379".into()),
            key_prefix: "test:".into(),
            ..Default::default()
        };
        let cache = RedisCache::new(&cfg).await.unwrap();

        assert!(cache.get("k1").await.unwrap().is_none());

        cache.set("k1", Bytes::from("v1"), None).await.unwrap();
        assert_eq!(cache.get("k1").await.unwrap().unwrap(), Bytes::from("v1"));

        assert!(cache.delete("k1").await.unwrap());
        assert!(cache.get("k1").await.unwrap().is_none());

        cache.clear().await.ok();
    }

    #[tokio::test]
    #[ignore = "requires running Redis"]
    async fn redis_ttl_expiry() {
        let cfg = CacheInstanceConfig {
            backend: "redis".into(),
            url: Some("redis://127.0.0.1:6379".into()),
            key_prefix: "test_ttl:".into(),
            ..Default::default()
        };
        let cache = RedisCache::new(&cfg).await.unwrap();

        cache
            .set("k", Bytes::from("v"), Some(Duration::from_secs(1)))
            .await
            .unwrap();
        assert!(cache.get("k").await.unwrap().is_some());

        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(cache.get("k").await.unwrap().is_none());

        cache.clear().await.ok();
    }

    #[tokio::test]
    #[ignore = "requires running Redis"]
    async fn redis_increment() {
        let cfg = CacheInstanceConfig {
            backend: "redis".into(),
            url: Some("redis://127.0.0.1:6379".into()),
            key_prefix: "test_incr:".into(),
            ..Default::default()
        };
        let cache = RedisCache::new(&cfg).await.unwrap();

        assert_eq!(cache.increment("cnt").await.unwrap(), 1);
        assert_eq!(cache.increment("cnt").await.unwrap(), 2);

        cache.clear().await.ok();
    }
}
