use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use bytes::Bytes;
use governor::clock::Clock;
use governor::{Quota, RateLimiter};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::cache::{CacheBackend, CacheError, CacheFactory, CacheStats};
use crate::error::GatewayError;
use crate::types::{ChatRequest, ChatResponse, TokenUsage};

// ===== Request Extensions =====

/// Provider name attached to request extensions by the API wiring and
/// consumed by the rate-limit and cost-meter layers.
#[derive(Debug, Clone)]
pub struct ProviderName(pub String);

/// Validated API key attached to request extensions by the auth middleware
/// and consumed by the per-key rate limiter.
#[derive(Debug, Clone)]
pub struct ValidatedApiKey(pub String);

// ===== Tower Layers =====

pub mod auth_layer;
pub mod cache_layer;
pub mod cost_meter_layer;
pub mod rate_limit_layer;

pub use auth_layer::AuthLayer;
pub use cache_layer::CacheLayer;
pub use cost_meter_layer::CostMeterLayer;
pub use rate_limit_layer::RateLimitLayer;

// ===== Rate Limiter =====

/// Per-provider rate limiter using the governor crate
pub struct ProviderRateLimiter {
    limiters: HashMap<String, governor::DefaultDirectRateLimiter>,
}

impl ProviderRateLimiter {
    /// Create rate limiters from provider configurations
    pub fn from_config(providers: &HashMap<String, gateway_config::schema::ProviderConfig>) -> Self {
        let mut limiters = HashMap::new();

        for (name, config) in providers {
            if let Some(rate_limit) = &config.rate_limit {
                if let Some(rpm) = rate_limit.requests_per_minute {
                    if let Some(non_zero) = NonZeroU32::new(rpm) {
                        let quota = Quota::per_minute(non_zero);
                        let limiter = RateLimiter::direct(quota);
                        limiters.insert(name.clone(), limiter);
                        info!(
                            "Rate limiter initialized for provider '{}': {} req/min",
                            name, rpm
                        );
                    }
                }
            }
        }

        Self { limiters }
    }

    /// Check if a request is allowed for the given provider
    pub async fn check_rate_limit(&self, provider: &str) -> Result<(), GatewayError> {
        if let Some(limiter) = self.limiters.get(provider) {
            match limiter.check() {
                Ok(()) => {
                    debug!("Rate limit check passed for provider '{}'", provider);
                    Ok(())
                }
                Err(not_until) => {
                    warn!("Rate limit exceeded for provider '{}'", provider);
                    let clock = governor::clock::QuantaClock::default();
                    Err(GatewayError::RateLimitExceeded(format!(
                        "Rate limit exceeded for provider '{}'. Retry after {:?}",
                        provider,
                        not_until.wait_time_from(clock.now())
                    )))
                }
            }
        } else {
            Ok(()) // No rate limiter configured for this provider
        }
    }
}

/// Per-key rate limiter using the governor crate.  A single quota is shared
/// across all API keys — identical semantics to the per-provider limiter.
pub struct KeyRateLimiter {
    limiter: Option<governor::DefaultDirectRateLimiter>,
}

impl KeyRateLimiter {
    /// Build from the auth-level `RateLimitConfig`.  `None` when no per-key
    /// limit is configured (every key passes).
    pub fn from_config(config: Option<&gateway_config::schema::RateLimitConfig>) -> Self {
        let limiter = config.and_then(|rl| {
            rl.requests_per_minute.and_then(|rpm| {
                NonZeroU32::new(rpm).map(|nz| {
                    let quota = Quota::per_minute(nz);
                    let limiter = RateLimiter::direct(quota);
                    info!("Per-key rate limiter initialized: {} req/min", rpm);
                    limiter
                })
            })
        });
        Self { limiter }
    }

    /// Check whether the given API key is within its rate limit.
    pub async fn check_rate_limit(&self, key: &str) -> Result<(), GatewayError> {
        if let Some(limiter) = &self.limiter {
            match limiter.check() {
                Ok(()) => {
                    debug!("Per-key rate limit check passed for key '{}'", key);
                    Ok(())
                }
                Err(not_until) => {
                    warn!("Per-key rate limit exceeded for key '{}'", key);
                    let clock = governor::clock::QuantaClock::default();
                    Err(GatewayError::RateLimitExceeded(format!(
                        "Rate limit exceeded for key '{}'. Retry after {:?}",
                        key,
                        not_until.wait_time_from(clock.now())
                    )))
                }
            }
        } else {
            Ok(()) // No per-key rate limiter configured
        }
    }
}

// ===== Cache =====

/// Chat response cache backed by a pluggable [`CacheBackend`].
///
/// Wraps a backend created by [`CacheFactory`] from configuration, so the
/// same facade can sit on top of in-memory (moka), Redis/Valkey, or a custom
/// backend without callers changing.
pub struct ChatCache {
    backend: Arc<dyn CacheBackend>,
}

impl ChatCache {
    /// Create a new chat cache from configuration.
    ///
    /// The backend is selected by `config.backend` and built by
    /// [`CacheFactory::create`]. Legacy flat configs (no `backend` field)
    /// default to the in-memory backend.
    pub async fn new(config: &gateway_config::schema::CacheConfig) -> Result<Self, CacheError> {
        let instance = crate::cache::CacheInstanceConfig {
            backend: config.backend.clone(),
            enabled: config.enabled,
            ttl_seconds: config.ttl_seconds,
            max_size: config.max_size,
            url: config.url.clone(),
            password: config.password.clone(),
            database: config.database,
            pool_size: config.pool_size,
            key_prefix: config.key_prefix.clone(),
        };
        let backend = CacheFactory::create(&instance).await?;
        Ok(Self { backend })
    }

    /// Wrap an already-constructed backend (used by tests and custom wiring).
    pub fn from_backend(backend: Arc<dyn CacheBackend>) -> Self {
        Self { backend }
    }

    /// Generate a cache key from a chat request
    fn cache_key(request: &ChatRequest) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        request.model.hash(&mut hasher);

        // Serialize messages to bytes for hashing since Message doesn't derive Hash
        if let Ok(msg_json) = serde_json::to_vec(&request.messages) {
            msg_json.hash(&mut hasher);
        }

        request.temperature.map(|t| t.to_bits()).hash(&mut hasher);
        request.max_tokens.hash(&mut hasher);

        format!("chat:{:x}", hasher.finish())
    }

    /// Get a cached response if available
    pub async fn get(&self, request: &ChatRequest) -> Option<Bytes> {
        let key = Self::cache_key(request);
        match self.backend.get(&key).await {
            Ok(Some(bytes)) => {
                debug!("Cache hit for key: {}", key);
                Some(bytes)
            }
            Ok(None) => None,
            Err(e) => {
                warn!("Cache get failed for key {}: {}", key, e);
                None
            }
        }
    }

    /// Store a response in the cache
    pub async fn put(&self, request: &ChatRequest, response: &ChatResponse) {
        let key = Self::cache_key(request);
        debug!("Cache put for key: {}", key);
        if let Ok(bytes) = serde_json::to_vec(response) {
            self.backend.set(&key, Bytes::from(bytes), None).await.ok();
        }
    }

    /// Clear all cached entries
    pub async fn clear(&self) {
        self.backend.clear().await.ok();
        info!("Chat cache cleared");
    }

    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        self.backend.stats()
    }
}

// ===== Auth Validator =====

/// API key authentication validator
pub struct AuthValidator {
    api_keys: Vec<String>,
    required: bool,
}

impl AuthValidator {
    /// Create a new auth validator with the given API keys
    pub fn new(api_keys: Vec<String>, required: bool) -> Self {
        info!(
            "Auth middleware initialized: required={}, keys_configured={}",
            required,
            api_keys.len()
        );
        Self { api_keys, required }
    }

    /// Validate an API key. Returns the validated key string on success so
    /// downstream middleware (rate limiter) can key on it.
    pub fn validate_api_key(&self, key: Option<&str>) -> Result<Option<String>, GatewayError> {
        match key {
            Some(key) => {
                if self.api_keys.is_empty() || self.api_keys.contains(&key.to_string()) {
                    debug!("API key validated successfully");
                    Ok(Some(key.to_string()))
                } else {
                    warn!("Invalid API key provided");
                    Err(GatewayError::Authentication("Invalid API key".to_string()))
                }
            }
            None => {
                if self.required {
                    warn!("API key required but not provided");
                    Err(GatewayError::Authentication("API key required".to_string()))
                } else {
                    Ok(None)
                }
            }
        }
    }
}

// ===== Cost Meter =====

/// Tracks token usage and request counts for metering
pub struct CostMeter {
    total_requests: AtomicU64,
    total_prompt_tokens: AtomicU64,
    total_completion_tokens: AtomicU64,
    estimated_cost: AtomicU64,
    provider_requests: RwLock<HashMap<String, u64>>,
    provider_tokens: RwLock<HashMap<String, u64>>,
    enabled: bool,
    has_cost_estimate: bool,
}

/// Cost metering statistics
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MeteringStats {
    pub total_requests: u64,
    pub total_prompt_tokens: u64,
    pub total_completion_tokens: u64,
    pub total_tokens: u64,
    pub estimated_cost: u64,
    pub provider_requests: HashMap<String, u64>,
    pub provider_tokens: HashMap<String, u64>,
}

impl CostMeter {
    /// Create a new cost meter from configuration
    pub fn new(config: &gateway_config::schema::MeteringConfig) -> Self {
        use gateway_config::schema::MetricType;
        let has_cost_estimate = config.metrics.contains(&MetricType::CostEstimate);
        info!(
            "Cost meter initialized: enabled={}, metrics={:?}",
            config.enabled, config.metrics
        );
        Self {
            total_requests: AtomicU64::new(0),
            total_prompt_tokens: AtomicU64::new(0),
            total_completion_tokens: AtomicU64::new(0),
            estimated_cost: AtomicU64::new(0),
            provider_requests: RwLock::new(HashMap::new()),
            provider_tokens: RwLock::new(HashMap::new()),
            enabled: config.enabled,
            has_cost_estimate,
        }
    }

    /// Record a completed request: tracks request/token totals and per-provider
    /// token usage.
    pub async fn record_request(&self, provider: &str, usage: &TokenUsage) {
        if !self.enabled {
            return;
        }

        self.total_requests.fetch_add(1, Ordering::Relaxed);
        self.total_prompt_tokens
            .fetch_add(usage.prompt_tokens as u64, Ordering::Relaxed);
        self.total_completion_tokens
            .fetch_add(usage.completion_tokens as u64, Ordering::Relaxed);

        let mut provider_requests = self.provider_requests.write().await;
        *provider_requests.entry(provider.to_string()).or_insert(0) += 1;

        let mut provider_tokens = self.provider_tokens.write().await;
        *provider_tokens.entry(provider.to_string()).or_insert(0) += usage.total_tokens as u64;

        debug!(
            "Recorded request for provider '{}': {} tokens",
            provider, usage.total_tokens
        );
    }

    /// Record an estimated cost (in micro-units) for a completed request
    pub async fn record_estimated_cost(&self, micro_cost: u64) {
        if !self.enabled {
            return;
        }
        self.estimated_cost.fetch_add(micro_cost, Ordering::Relaxed);
        debug!("Recorded estimated cost: {} micro-units", micro_cost);
    }

    /// Get current metering statistics
    pub async fn stats(&self) -> MeteringStats {
        let provider_requests = self.provider_requests.read().await.clone();
        let provider_tokens = self.provider_tokens.read().await.clone();
        let prompt = self.total_prompt_tokens.load(Ordering::Relaxed);
        let completion = self.total_completion_tokens.load(Ordering::Relaxed);

        MeteringStats {
            total_requests: self.total_requests.load(Ordering::Relaxed),
            total_prompt_tokens: prompt,
            total_completion_tokens: completion,
            total_tokens: prompt + completion,
            estimated_cost: self.estimated_cost.load(Ordering::Relaxed),
            provider_requests,
            provider_tokens,
        }
    }

    /// Check if metering is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Check if CostEstimate metric is enabled
    pub fn has_cost_estimate(&self) -> bool {
        self.has_cost_estimate
    }
}

#[cfg(test)]
mod tests;
