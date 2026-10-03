//! Configuration hot-reload support.
//!
//! Provides [`Rebuildable`] — a `tokio::sync::RwLock`-backed wrapper that lets
//! the config watcher swap derived state atomically while request handlers
//! read it via async `read()`.

use gateway_config::schema::GatewayConfig;
use tracing::info;

use crate::error::GatewayError;
use crate::middleware::{AuthValidator, KeyRateLimiter, ProviderRateLimiter};
use crate::router::Router;

/// Wrapper that holds a value behind `tokio::sync::RwLock` for atomic swap
/// on config reload.
///
/// `tokio::sync::RwLock` is used (not `parking_lot`) because the inner value
/// may be held across `.await` points (e.g. `Router::route()` is async).
///
/// Config changes are infrequent operational events, so write contention is
/// negligible. Read contention is also negligible because the lock is only
/// held for the duration of a borrow (not across await points for most fields).
pub struct Rebuildable<T> {
    inner: tokio::sync::RwLock<T>,
}

impl<T> Rebuildable<T> {
    /// Create a new `Rebuildable` wrapping the given value.
    pub fn new(value: T) -> Self {
        Self {
            inner: tokio::sync::RwLock::new(value),
        }
    }

    /// Replace the inner value, returning the old value.
    pub fn replace(&self, value: T) -> T {
        // We use blocking write because config reload is infrequent and
        // short-lived. The write lock is held only for the pointer swap.
        // Panics when called from within an async runtime thread — use
        // [`swap`](Self::swap) there instead.
        let mut guard = self.inner.blocking_write();
        std::mem::replace(&mut *guard, value)
    }

    /// Replace the inner value asynchronously, returning the old value.
    ///
    /// Safe to call from within an async runtime (request handlers, config
    /// watcher task) — unlike [`replace`](Self::replace), which panics there.
    pub async fn swap(&self, value: T) -> T {
        let mut guard = self.inner.write().await;
        std::mem::replace(&mut *guard, value)
    }

    /// Read access to the inner value. Returns a guard that implements
    /// `Deref<Target=T>`.
    ///
    /// The guard is `Send` so it can be held across `.await` points, but
    /// avoid holding it for long async operations to minimize write contention.
    pub async fn read(&self) -> tokio::sync::RwLockReadGuard<'_, T> {
        self.inner.read().await
    }
}

/// Rebuild all gateway state from a new configuration.
///
/// Called by the config watcher after a successful config load. Each construct
/// is rebuilt independently — brief inconsistency between rebuilds is
/// acceptable (requests see either old or new state, never corruption).
///
/// The configured rate-limit cache backend (if any) is carried across reloads
/// via `cache_instances`, so a reload never silently degrades a distributed
/// limiter back to the in-memory governor path.
pub async fn rebuild_all(
    rate_limiter: &Rebuildable<ProviderRateLimiter>,
    key_rate_limiter: &Rebuildable<KeyRateLimiter>,
    auth: &Rebuildable<AuthValidator>,
    router: &Rebuildable<Router>,
    cache_instances: &crate::cache::CacheInstances,
    config: &GatewayConfig,
) -> Result<(), GatewayError> {
    let new_rate_limiter = ProviderRateLimiter::with_backend(&config.providers, cache_instances.rate_limit());
    rate_limiter.swap(new_rate_limiter).await;
    info!("Provider rate limiters rebuilt");

    let new_key_rate_limiter = KeyRateLimiter::from_config(config.auth.rate_limit.as_ref());
    key_rate_limiter.swap(new_key_rate_limiter).await;
    info!("Key rate limiter rebuilt");

    let new_auth = AuthValidator::new(config.auth.api_keys.clone(), config.auth.required);
    auth.swap(new_auth).await;
    info!("Auth validator rebuilt");

    let new_router = Router::new(config)?;
    router.swap(new_router).await;
    info!("Router rebuilt from new config");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gateway_config::schema::{ProviderConfig, RateLimitConfig, RoutingConfig, ServerConfig};
    use std::collections::HashMap;

    fn epoch_minute() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            / 60
    }

    /// Config valid for `Router::new`, with `openai` limited to 1 rpm and a
    /// `rate_limit` cache instance configured.
    fn test_config() -> GatewayConfig {
        let mut providers = HashMap::new();
        providers.insert(
            "openai".to_string(),
            ProviderConfig {
                api_key: "test-key".to_string(),
                base_url: "https://api.openai.com/v1".to_string(),
                models: vec!["gpt-4".to_string(), "gpt-3.5-turbo".to_string()],
                rate_limit: Some(RateLimitConfig {
                    requests_per_minute: Some(1),
                    tokens_per_minute: None,
                }),
                deployment: None,
                api_version: None,
                project: None,
                location: None,
                access_key: None,
                secret_key: None,
                region: None,
                connection_pool: None,
                tls: None,
            },
        );
        providers.insert(
            "anthropic".to_string(),
            ProviderConfig {
                api_key: "test-key".to_string(),
                base_url: "https://api.anthropic.com".to_string(),
                models: vec!["claude-3-opus-20240229".to_string()],
                rate_limit: None,
                deployment: None,
                api_version: None,
                project: None,
                location: None,
                access_key: None,
                secret_key: None,
                region: None,
                connection_pool: None,
                tls: None,
            },
        );

        let mut config = GatewayConfig {
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 8080,
                workers: 4,
                tls: Default::default(),
                http2: Default::default(),
                http3: Default::default(),
                limits: Default::default(),
            },
            providers,
            routing: RoutingConfig {
                default_provider: "openai".to_string(),
                fallback_providers: vec!["anthropic".to_string()],
            },
            cache: Default::default(),
            telemetry: Default::default(),
            metering: Default::default(),
            auth: Default::default(),
            storage: Default::default(),
            usage_telemetry: Default::default(),
            events: Default::default(),
            mcp: Default::default(),
            governance: None,
            virtual_keys: Default::default(),
            audit: Default::default(),
            alerting: Default::default(),
        };
        config.cache.instances.insert(
            "rate_limit".to_string(),
            gateway_config::schema::CacheInstanceConfig {
                ttl_seconds: 60,
                ..Default::default()
            },
        );
        config
    }

    /// Task 3.2: a limiter backed by a `rate_limit` instance must keep that
    /// backend across `rebuild_all`, and must still reject over-limit calls.
    ///
    /// `rebuild_all` is async (it swaps via `Rebuildable::swap`), so the whole
    /// flow runs inside `block_on`.
    #[test]
    fn rebuild_all_carries_rate_limit_backend() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");

        // Retry if the fixed 60s window rolls over mid-test (rare); each
        // attempt uses fresh limiter/backend state.
        for _ in 0..3 {
            let window = epoch_minute();
            let config = test_config();
            let (has_backend, first, second) = rt.block_on(async {
                let instances = crate::cache::CacheInstances::from_config(&config.cache)
                    .await
                    .expect("registry from test config");

                let limiter = ProviderRateLimiter::with_backend(&config.providers, instances.rate_limit());
                let rate_limiter = Rebuildable::new(limiter);
                let key_rate_limiter = Rebuildable::new(KeyRateLimiter::from_config(None));
                let auth = Rebuildable::new(AuthValidator::new(vec![], false));
                let router = Rebuildable::new(Router::new(&config).expect("test router"));

                rebuild_all(
                    &rate_limiter,
                    &key_rate_limiter,
                    &auth,
                    &router,
                    &instances,
                    &config,
                )
                .await
                .expect("rebuild_all");

                let rebuilt = rate_limiter.read().await;
                let has_backend = rebuilt.backend().is_some();
                let first = rebuilt.check_rate_limit("openai").await;
                let second = rebuilt.check_rate_limit("openai").await;
                (has_backend, first, second)
            });
            if epoch_minute() != window {
                continue;
            }

            assert!(
                has_backend,
                "rebuilt limiter must keep the configured rate_limit backend"
            );
            assert!(first.is_ok(), "first call must be allowed");
            assert!(
                second.is_err(),
                "over-limit call must still be rejected after rebuild"
            );
            return;
        }
        panic!("rate-limit window rolled over repeatedly");
    }
}
