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
        let mut guard = self.inner.blocking_write();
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
pub fn rebuild_all(
    rate_limiter: &Rebuildable<ProviderRateLimiter>,
    key_rate_limiter: &Rebuildable<KeyRateLimiter>,
    auth: &Rebuildable<AuthValidator>,
    router: &Rebuildable<Router>,
    config: &GatewayConfig,
) -> Result<(), GatewayError> {
    let new_rate_limiter = ProviderRateLimiter::from_config(&config.providers);
    rate_limiter.replace(new_rate_limiter);
    info!("Provider rate limiters rebuilt");

    let new_key_rate_limiter = KeyRateLimiter::from_config(config.auth.rate_limit.as_ref());
    key_rate_limiter.replace(new_key_rate_limiter);
    info!("Key rate limiter rebuilt");

    let new_auth = AuthValidator::new(config.auth.api_keys.clone(), config.auth.required);
    auth.replace(new_auth);
    info!("Auth validator rebuilt");

    let new_router = Router::new(config)?;
    router.replace(new_router);
    info!("Router rebuilt from new config");

    Ok(())
}
