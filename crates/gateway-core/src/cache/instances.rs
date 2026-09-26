//! Named cache instance registry.
//!
//! [`CacheInstances`] resolves the `cache.instances` map from configuration
//! into the three named backends — `response`, `rate_limit`, and `session` —
//! each with the spec's exact fallbacks:
//!
//! - `response` — always present. Built from the `instances.response` entry
//!   when configured (wholesale — flat `cache` fields are ignored), otherwise
//!   from the flat `cache` fields with today's legacy mapping.
//! - `rate_limit` — `Some` only when a `rate_limit` instance is configured
//!   *and* enabled; `None` falls back to the governor limiter.
//! - `session` — `Some` only when a `session` instance is configured *and*
//!   enabled; `None` means a no-op session cache.
//!
//! Unknown instance keys are logged with a warning and ignored. An unknown
//! `backend` string fails startup via [`CacheError::UnsupportedBackend`]
//! (the factory's fail-fast contract).

use super::{CacheError, CacheFactory, CacheInstanceConfig, DynCacheBackend};

/// Instance names the registry understands; anything else in
/// `cache.instances` is warned about and ignored.
const KNOWN_INSTANCES: [&str; 3] = ["response", "rate_limit", "session"];

impl From<&gateway_config::schema::CacheInstanceConfig> for CacheInstanceConfig {
    fn from(cfg: &gateway_config::schema::CacheInstanceConfig) -> Self {
        Self {
            backend: cfg.backend.clone(),
            enabled: cfg.enabled,
            ttl_seconds: cfg.ttl_seconds,
            max_size: cfg.max_size,
            url: cfg.url.clone(),
            password: cfg.password.clone(),
            database: cfg.database,
            pool_size: cfg.pool_size,
            key_prefix: cfg.key_prefix.clone(),
        }
    }
}

/// The named cache backends resolved from [`gateway_config::schema::CacheConfig`].
///
/// Built once at startup via [`CacheInstances::from_config`] (unbuildable
/// instance configs fail fast), then shared by subsystems: the response-cache
/// middleware holds the [`response`](CacheInstances::response) backend, the
/// rate limiter takes the [`rate_limit`](CacheInstances::rate_limit) backend
/// when present, and [`SessionCache`](super::SessionCache) wraps
/// [`session`](CacheInstances::session).
#[derive(Debug, Clone)]
pub struct CacheInstances {
    response: DynCacheBackend,
    rate_limit: Option<DynCacheBackend>,
    session: Option<DynCacheBackend>,
}

impl CacheInstances {
    /// Build the registry from cache configuration.
    ///
    /// The `response` backend is resolved by [`CacheInstances::response_backend`];
    /// `rate_limit` and `session` are built only when their named instance is
    /// present and enabled, otherwise they are `None`. Unknown instance names
    /// are logged with `tracing::warn!` and ignored. Backend construction
    /// errors (e.g. an unknown `backend` string) propagate so startup can
    /// fail fast.
    pub async fn from_config(config: &gateway_config::schema::CacheConfig) -> Result<Self, CacheError> {
        for name in config.instances.keys() {
            if !KNOWN_INSTANCES.contains(&name.as_str()) {
                let known = KNOWN_INSTANCES.join(", ");
                tracing::warn!("unknown cache instance '{name}' ignored (known instances: {known})");
            }
        }

        let response = Self::response_backend(config).await?;
        let rate_limit = Self::optional_backend(config, "rate_limit").await?;
        let session = Self::optional_backend(config, "session").await?;
        Ok(Self {
            response,
            rate_limit,
            session,
        })
    }

    /// Build the response-cache backend from configuration.
    ///
    /// When `instances.response` is present it is used **wholesale** — the
    /// flat `cache` fields are ignored (no per-field merge). When absent, the
    /// flat fields map exactly as `ChatCache::new` has always mapped them.
    /// An `enabled: false` response entry is still built; the backend itself
    /// becomes a no-op (flat-config parity).
    pub async fn response_backend(config: &gateway_config::schema::CacheConfig) -> Result<DynCacheBackend, CacheError> {
        let instance = match config.instances.get("response") {
            Some(inst) => CacheInstanceConfig::from(inst),
            None => CacheInstanceConfig {
                backend: config.backend.clone(),
                enabled: config.enabled,
                ttl_seconds: config.ttl_seconds,
                max_size: config.max_size,
                url: config.url.clone(),
                password: config.password.clone(),
                database: config.database,
                pool_size: config.pool_size,
                key_prefix: config.key_prefix.clone(),
            },
        };
        CacheFactory::create(&instance).await
    }

    /// The response-cache backend (always present).
    pub fn response(&self) -> &DynCacheBackend {
        &self.response
    }

    /// The rate-limit state backend, if a `rate_limit` instance is
    /// configured and enabled; `None` means governor fallback.
    pub fn rate_limit(&self) -> Option<DynCacheBackend> {
        self.rate_limit.clone()
    }

    /// The session backend, if a `session` instance is configured and
    /// enabled; `None` means no-op session caching.
    pub fn session(&self) -> Option<DynCacheBackend> {
        self.session.clone()
    }

    /// Build an optional named backend: present-and-enabled entries go
    /// through the factory (errors propagate); absent or disabled entries
    /// yield `None`.
    async fn optional_backend(
        config: &gateway_config::schema::CacheConfig,
        name: &str,
    ) -> Result<Option<DynCacheBackend>, CacheError> {
        match config.instances.get(name) {
            Some(inst) if inst.enabled => Ok(Some(
                CacheFactory::create(&CacheInstanceConfig::from(inst)).await?,
            )),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use gateway_config::schema::CacheConfig;

    use super::*;
    use crate::cache::CacheBackend;

    fn instance(backend: &str, enabled: bool) -> gateway_config::schema::CacheInstanceConfig {
        gateway_config::schema::CacheInstanceConfig {
            backend: backend.to_string(),
            enabled,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn flat_only_config_builds_response_and_skips_side_instances() {
        let config = CacheConfig::default();
        let registry = CacheInstances::from_config(&config).await.unwrap();

        assert!(registry.response().stats().enabled);
        assert!(registry.rate_limit().is_none());
        assert!(registry.session().is_none());
    }

    #[tokio::test]
    async fn response_instance_overrides_flat_fields_wholesale() {
        let mut config = CacheConfig::default();
        assert!(config.enabled); // flat config says enabled...
        config
            .instances
            .insert("response".to_string(), instance("memory", false));

        let registry = CacheInstances::from_config(&config).await.unwrap();
        // ...but the named entry wins wholesale: the backend is built disabled.
        assert!(!registry.response().stats().enabled);
    }

    #[tokio::test]
    async fn distinct_instances_are_independent() {
        let mut config = CacheConfig::default();
        config.instances.insert(
            "rate_limit".to_string(),
            gateway_config::schema::CacheInstanceConfig {
                key_prefix: "rl:".to_string(),
                ..Default::default()
            },
        );
        config.instances.insert(
            "session".to_string(),
            gateway_config::schema::CacheInstanceConfig {
                key_prefix: "session:".to_string(),
                ..Default::default()
            },
        );

        let registry = CacheInstances::from_config(&config).await.unwrap();
        let session = registry.session().expect("session instance configured");
        assert!(registry.rate_limit().is_some());

        session
            .set("shared-key", Bytes::from("session-value"), None)
            .await
            .unwrap();

        // Written through the session backend, invisible from the response one.
        assert!(
            registry
                .response()
                .get("shared-key")
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            session.get("shared-key").await.unwrap(),
            Some(Bytes::from("session-value"))
        );
    }

    #[tokio::test]
    async fn unknown_instance_name_is_tolerated() {
        let mut config = CacheConfig::default();
        config
            .instances
            .insert("mystery".to_string(), instance("memory", true));

        let registry = CacheInstances::from_config(&config).await.unwrap();
        assert!(registry.response().stats().enabled);
        assert!(registry.rate_limit().is_none());
        assert!(registry.session().is_none());
    }

    #[tokio::test]
    async fn unsupported_response_backend_fails_startup() {
        let mut config = CacheConfig::default();
        config
            .instances
            .insert("response".to_string(), instance("memcached", true));

        let err = CacheInstances::from_config(&config).await.unwrap_err();
        assert!(matches!(err, CacheError::UnsupportedBackend(_)));

        let direct = CacheInstances::response_backend(&config).await.unwrap_err();
        assert!(matches!(direct, CacheError::UnsupportedBackend(_)));
    }

    #[tokio::test]
    async fn disabled_side_instances_yield_none() {
        let mut config = CacheConfig::default();
        config
            .instances
            .insert("rate_limit".to_string(), instance("memory", false));
        config
            .instances
            .insert("session".to_string(), instance("memory", false));

        let registry = CacheInstances::from_config(&config).await.unwrap();
        assert!(registry.rate_limit().is_none());
        assert!(registry.session().is_none());
        // The response instance still comes from the flat fields.
        assert!(registry.response().stats().enabled);
    }

    #[test]
    fn from_impl_converts_every_field() {
        let schema_cfg = gateway_config::schema::CacheInstanceConfig {
            backend: "redis".into(),
            enabled: true,
            ttl_seconds: 120,
            max_size: 5000,
            url: Some("redis://localhost:6379".into()),
            password: Some("secret".into()),
            database: 2,
            pool_size: 10,
            key_prefix: "my:".into(),
        };
        let core: CacheInstanceConfig = (&schema_cfg).into();
        assert_eq!(core.backend, "redis");
        assert!(core.enabled);
        assert_eq!(core.ttl_seconds, 120);
        assert_eq!(core.max_size, 5000);
        assert_eq!(core.url.as_deref(), Some("redis://localhost:6379"));
        assert_eq!(core.password.as_deref(), Some("secret"));
        assert_eq!(core.database, 2);
        assert_eq!(core.pool_size, 10);
        assert_eq!(core.key_prefix, "my:");
    }
}
