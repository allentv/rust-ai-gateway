use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bytes::Bytes;
use chrono::{DateTime, Utc};
use governor::clock::Clock;
use governor::{Quota, RateLimiter};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::cache::{CacheBackend, CacheError, CacheStats};
use crate::error::GatewayError;
use crate::key_store::budget::{BudgetError, KeyUsageTracker};
use crate::types::{ChatRequest, ChatResponse, TokenUsage};

// ===== Request Extensions =====

/// Provider name attached to request extensions by the API wiring and
/// consumed by the rate-limit and cost-meter layers.
#[derive(Debug, Clone)]
pub struct ProviderName(pub String);

/// Validated API key attached to request extensions by the auth middleware
/// and consumed by the per-key rate limiter.
#[derive(Debug, Clone)]
pub struct ValidatedApiKey {
    pub key_id: String,
    pub label: String,
}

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

/// Per-provider rate limiter using the governor crate.
///
/// When constructed via [`ProviderRateLimiter::with_backend`] with a cache
/// backend, checks count fixed 60-second windows in that backend (enabling
/// distributed rate limiting across gateway instances); otherwise the
/// in-memory governor path runs.
pub struct ProviderRateLimiter {
    limiters: HashMap<String, governor::DefaultDirectRateLimiter>,
    backend: Option<crate::cache::DynCacheBackend>,
    /// Provider -> configured `requests_per_minute` (backend path only).
    rpm: HashMap<String, u64>,
}

impl ProviderRateLimiter {
    /// Create rate limiters from provider configurations (in-memory governor path).
    pub fn from_config(providers: &HashMap<String, gateway_config::schema::ProviderConfig>) -> Self {
        Self::with_backend(providers, None)
    }

    /// Create rate limiters, optionally backed by a cache backend.
    ///
    /// The governor map is always built (cheap, and kept for parity), but
    /// when `backend` is `Some` [`Self::check_rate_limit`] uses fixed 60-second
    /// window counters in the backend instead.
    pub fn with_backend(
        providers: &HashMap<String, gateway_config::schema::ProviderConfig>,
        backend: Option<crate::cache::DynCacheBackend>,
    ) -> Self {
        let mut limiters = HashMap::new();
        let mut rpm = HashMap::new();

        for (name, config) in providers {
            if let Some(rate_limit) = &config.rate_limit
                && let Some(requests) = rate_limit.requests_per_minute
                && let Some(non_zero) = NonZeroU32::new(requests)
            {
                let quota = Quota::per_minute(non_zero);
                let limiter = RateLimiter::direct(quota);
                limiters.insert(name.clone(), limiter);
                rpm.insert(name.clone(), u64::from(requests));
                info!(
                    "Rate limiter initialized for provider '{}': {} req/min",
                    name, requests
                );
            }
        }

        Self {
            limiters,
            backend,
            rpm,
        }
    }

    /// The cache backend used for rate-limit counters, if configured.
    ///
    /// Returns an `Arc` clone; `None` means the governor path is active.
    pub fn backend(&self) -> Option<crate::cache::DynCacheBackend> {
        self.backend.clone()
    }

    /// Check if a request is allowed for the given provider
    pub async fn check_rate_limit(&self, provider: &str) -> Result<(), GatewayError> {
        if let Some(backend) = &self.backend {
            return self.check_rate_limit_backend(backend, provider).await;
        }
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

    /// Backend-backed check: fixed 60-second window counters.
    ///
    /// Backend errors are logged and failed open — a cache outage must not
    /// take the gateway down.
    async fn check_rate_limit_backend(
        &self,
        backend: &crate::cache::DynCacheBackend,
        provider: &str,
    ) -> Result<(), GatewayError> {
        let Some(limit) = self.rpm.get(provider) else {
            return Ok(()); // No rate limit configured for this provider
        };

        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        // Backends apply their own `key_prefix` internally; the key is plain.
        let epoch_minute = now_secs / 60;
        let key = format!("{}:{}", provider, epoch_minute);

        let count = match backend.increment(&key).await {
            Ok(count) => count,
            Err(e) => {
                warn!(
                    "Rate limit backend increment failed for provider '{}': {}; failing open",
                    provider, e
                );
                return Ok(());
            }
        };

        // `increment` creates the window counter without expiry; attach the
        // 60s TTL on the first hit of each window.
        if count == 1
            && let Err(e) = backend
                .set(
                    &key,
                    Bytes::from(count.to_string()),
                    Some(Duration::from_secs(60)),
                )
                .await
        {
            warn!(
                "Rate limit backend failed to attach window TTL for provider '{}': {}",
                provider, e
            );
        }

        if count > *limit {
            warn!("Rate limit exceeded for provider '{}'", provider);
            return Err(GatewayError::RateLimitExceeded(format!(
                "Rate limit exceeded for provider '{}'. Retry after {}s",
                provider,
                60 - (now_secs % 60)
            )));
        }

        debug!("Rate limit check passed for provider '{}'", provider);
        Ok(())
    }
}

/// Per-key rate limiter using the governor crate.  A single quota is shared
/// across all API keys — identical semantics to the per-provider limiter.
pub struct KeyRateLimiter {
    limiter: Option<governor::DefaultKeyedRateLimiter<String>>,
}

impl KeyRateLimiter {
    /// Build from the auth-level `RateLimitConfig`.  `None` when no per-key
    /// limit is configured (every key passes).
    pub fn from_config(config: Option<&gateway_config::schema::RateLimitConfig>) -> Self {
        let limiter = config.and_then(|rl| {
            rl.requests_per_minute.and_then(|rpm| {
                NonZeroU32::new(rpm).map(|nz| {
                    let quota = Quota::per_minute(nz);
                    let state = governor::state::keyed::DefaultKeyedStateStore::<String>::default();
                    let clock = governor::clock::DefaultClock::default();
                    let limiter = governor::RateLimiter::new(quota, state, &clock);
                    info!("Per-key rate limiter initialized: {} req/min", rpm);
                    limiter
                })
            })
        });
        Self { limiter }
    }

    /// Check whether the given API key ID is within its rate limit.
    pub async fn check_rate_limit(&self, key_id: &str) -> Result<(), GatewayError> {
        if let Some(limiter) = &self.limiter {
            match limiter.check_key(&key_id.to_string()) {
                Ok(()) => {
                    debug!("Per-key rate limit check passed for key_id '{}'", key_id);
                    Ok(())
                }
                Err(not_until) => {
                    warn!("Per-key rate limit exceeded for key_id '{}'", key_id);
                    let clock = governor::clock::QuantaClock::default();
                    Err(GatewayError::RateLimitExceeded(format!(
                        "Rate limit exceeded for key '{}'. Retry after {:?}",
                        key_id,
                        not_until.wait_time_from(clock.now())
                    )))
                }
            }
        } else {
            Ok(()) // No per-key rate limiter configured
        }
    }

    /// Check all per-key limits for a request: the governor RPM quota first
    /// (mapped to [`BudgetError::RpmExceeded`]), then TPM + budget via the
    /// usage [`KeyUsageTracker`].
    ///
    /// Synchronous: the governor path holds no `.await` (the tracker is
    /// `parking_lot`-backed), so wave-3 middleware can call this inline
    /// before spawning handler work.
    pub fn check_key_limits(
        &self,
        key_id: &str,
        tracker: &KeyUsageTracker,
        now: DateTime<Utc>,
    ) -> Result<(), BudgetError> {
        if let Some(limiter) = &self.limiter
            && limiter.check_key(&key_id.to_string()).is_err()
        {
            warn!("Per-key rate limit exceeded for key_id '{}'", key_id);
            return Err(BudgetError::RpmExceeded);
        }
        tracker.check(key_id, now)
    }
}

// ===== Cache =====

/// Chat response cache backed by a pluggable [`CacheBackend`].
///
/// Wraps the backend resolved for the `response` cache instance by
/// [`crate::cache::CacheInstances`], so the same facade can sit on top of
/// in-memory (moka), Redis/Valkey, or a custom backend without callers
/// changing.
pub struct ChatCache {
    backend: Arc<dyn CacheBackend>,
}

impl ChatCache {
    /// Create a new chat cache from configuration.
    ///
    /// The backend is resolved by
    /// [`CacheInstances::response_backend`](crate::cache::CacheInstances::response_backend):
    /// an `instances.response` entry wins wholesale, otherwise the legacy
    /// flat `CacheConfig` fields select the backend (in-memory by default).
    pub async fn new(config: &gateway_config::schema::CacheConfig) -> Result<Self, CacheError> {
        crate::cache::CacheInstances::response_backend(config)
            .await
            .map(|backend| Self { backend })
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
mod tests {
    use super::auth_layer::AuthLayer;
    use super::cache_layer::CacheLayer;
    use super::cost_meter_layer::CostMeterLayer;
    use super::rate_limit_layer::RateLimitLayer;
    use super::{AuthValidator, ChatCache, CostMeter, ProviderName, ProviderRateLimiter};
    use crate::types::{ChatRequest, ChatResponse, TokenUsage};
    use axum::{
        body::Body,
        extract::Request,
        http::{StatusCode, header},
        response::Response,
    };
    use gateway_config::schema::*;
    use std::collections::HashMap;
    use std::convert::Infallible;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tower::Layer;
    use tower::ServiceExt;
    use tower::service_fn;

    // ===== Shared test helpers =====

    pub(crate) fn test_request(model: &str) -> ChatRequest {
        ChatRequest {
            messages: vec![],
            model: model.to_string(),
            max_tokens: None,
            temperature: None,
            stream: false,
            provider: None,
            tools: None,
            tool_calls: None,
        }
    }

    pub(crate) fn test_response() -> ChatResponse {
        ChatResponse {
            id: "test".to_string(),
            content: "hello".to_string(),
            usage: TokenUsage::new(10, 20),
            model: "gpt-4".to_string(),
            provider: "openai".to_string(),
            created_at: chrono::Utc::now(),
        }
    }

    // ===== Core unit tests =====

    #[tokio::test]
    async fn test_rate_limiter_creation() {
        let mut providers = HashMap::new();
        providers.insert(
            "openai".to_string(),
            ProviderConfig {
                api_key: "test".to_string(),
                base_url: "https://api.openai.com/v1".to_string(),
                models: vec![],
                rate_limit: Some(RateLimitConfig {
                    requests_per_minute: Some(60),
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

        let limiter = ProviderRateLimiter::from_config(&providers);
        assert!(limiter.check_rate_limit("openai").await.is_ok());
        assert!(limiter.check_rate_limit("unknown").await.is_ok());
    }

    #[tokio::test]
    async fn test_cache_operations() {
        let config = CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        };
        let cache = ChatCache::new(&config).await.unwrap();

        let request = test_request("gpt-4");

        assert!(cache.get(&request).await.is_none());

        let response = test_response();

        cache.put(&request, &response).await;

        let cached = cache.get(&request).await;
        assert!(cached.is_some());
        let bytes = cached.unwrap();
        assert!(String::from_utf8_lossy(&bytes).contains("hello"));
        let parsed: ChatResponse = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.content, "hello");
        assert_eq!(parsed.usage.total_tokens, 30);
    }

    #[tokio::test]
    async fn test_cache_disabled() {
        let config = CacheConfig {
            enabled: false,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        };
        let cache = ChatCache::new(&config).await.unwrap();

        let request = test_request("gpt-4");
        let response = test_response();

        assert!(cache.get(&request).await.is_none());
        cache.put(&request, &response).await;
        assert!(cache.get(&request).await.is_none());
        assert_eq!(cache.stats().entry_count, 0);
    }

    #[tokio::test]
    async fn test_cache_key_uniqueness() {
        let config = CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        };
        let cache = ChatCache::new(&config).await.unwrap();

        let request = |temperature: Option<f32>, max_tokens: Option<u32>| ChatRequest {
            messages: vec![],
            model: "gpt-4".to_string(),
            max_tokens,
            temperature,
            stream: false,
            provider: None,
            tools: None,
            tool_calls: None,
        };

        let req_a = request(Some(0.5), Some(100));
        let req_b = request(Some(0.7), Some(100));
        let req_c = request(Some(0.5), Some(200));

        cache.put(&req_a, &test_response()).await;

        assert!(cache.get(&req_a).await.is_some());
        assert!(cache.get(&req_b).await.is_none());
        assert!(cache.get(&req_c).await.is_none());

        let req_dup = request(Some(0.5), Some(100));
        assert!(cache.get(&req_dup).await.is_some());
    }

    #[tokio::test]
    async fn test_cache_clear() {
        let config = CacheConfig {
            enabled: true,
            ttl_seconds: 60,
            max_size: 100,
            ..Default::default()
        };
        let cache = ChatCache::new(&config).await.unwrap();

        let request = test_request("gpt-4");
        cache.put(&request, &test_response()).await;
        assert!(cache.get(&request).await.is_some());

        cache.clear().await;

        assert!(cache.get(&request).await.is_none());
    }

    #[test]
    fn test_auth_validator() {
        let validator = AuthValidator::new(vec!["key1".to_string()], true);

        assert!(validator.validate_api_key(Some("key1")).is_ok());
        assert!(validator.validate_api_key(Some("wrong")).is_err());
        assert!(validator.validate_api_key(None).is_err());

        let validator2 = AuthValidator::new(vec![], false);
        assert!(validator2.validate_api_key(None).is_ok());
    }

    #[tokio::test]
    async fn test_cost_meter() {
        let config = MeteringConfig {
            enabled: true,
            metrics: vec![
                MetricType::RequestCount,
                MetricType::TokenUsage,
                MetricType::CostEstimate,
            ],
        };
        let meter = CostMeter::new(&config);

        let usage = TokenUsage::new(100, 50);
        meter.record_request("openai", &usage).await;
        meter.record_estimated_cost(1_000_000).await;

        let stats = meter.stats().await;
        assert_eq!(stats.total_requests, 1);
        assert_eq!(stats.total_prompt_tokens, 100);
        assert_eq!(stats.total_completion_tokens, 50);
        assert_eq!(stats.total_tokens, 150);
        assert_eq!(stats.provider_requests.get("openai"), Some(&1));
        assert_eq!(stats.provider_tokens.get("openai"), Some(&150));
        assert_eq!(stats.estimated_cost, 1_000_000);
    }

    // ===== Layer tests =====

    #[tokio::test]
    async fn test_auth_layer_rejects_missing_key() {
        let validator = Arc::new(AuthValidator::new(vec!["secret".to_string()], true));
        let layer = AuthLayer::new(validator);

        let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
        let svc = layer.layer(inner);

        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let resp = svc.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .header(header::AUTHORIZATION, "secret")
            .body(Body::from("{}"))
            .unwrap();
        let resp = svc.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&body[..], b"ok");
    }

    #[tokio::test]
    async fn test_rate_limit_layer_passthrough() {
        let limiter = Arc::new(ProviderRateLimiter::from_config(&HashMap::new()));
        let layer = RateLimitLayer::new(limiter);

        let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
        let svc = layer.layer(inner);

        let mut req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        req.extensions_mut()
            .insert(ProviderName("openai".to_string()));

        let resp = svc.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&body[..], b"ok");
    }

    #[tokio::test]
    async fn test_cache_layer_hit() {
        let cache = Arc::new(
            ChatCache::new(&CacheConfig {
                enabled: true,
                ttl_seconds: 60,
                max_size: 100,
                ..Default::default()
            })
            .await
            .unwrap(),
        );

        let request = test_request("gpt-4");
        let mut response = test_response();
        response.content = "cached-content".to_string();
        cache.put(&request, &response).await;

        let inner_calls = Arc::new(AtomicUsize::new(0));
        let inner_calls_clone = inner_calls.clone();
        let inner = service_fn(move |_req: Request| {
            let calls = inner_calls_clone.clone();
            async move {
                calls.fetch_add(1, Ordering::Relaxed);
                Ok::<_, Infallible>(Response::new(Body::from("uncached")))
            }
        });

        let layer = CacheLayer::new(cache);
        let svc = layer.layer(inner);

        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&request).unwrap()))
            .unwrap();
        let resp = svc.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(inner_calls.load(Ordering::Relaxed), 0);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&body).contains("cached-content"));
    }

    #[tokio::test]
    async fn test_cache_layer_miss_forwards() {
        let cache = Arc::new(
            ChatCache::new(&CacheConfig {
                enabled: true,
                ttl_seconds: 60,
                max_size: 100,
                ..Default::default()
            })
            .await
            .unwrap(),
        );
        let layer = CacheLayer::new(cache);

        let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("fresh"))) });
        let svc = layer.layer(inner);

        let request = test_request("gpt-4");
        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&request).unwrap()))
            .unwrap();
        let resp = svc.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&body[..], b"fresh");
    }

    #[tokio::test]
    async fn test_cost_meter_layer() {
        let meter = Arc::new(CostMeter::new(&MeteringConfig {
            enabled: true,
            metrics: vec![
                MetricType::RequestCount,
                MetricType::TokenUsage,
                MetricType::CostEstimate,
            ],
        }));
        let response = test_response();
        let inner = service_fn(move |_req: Request| {
            let bytes = serde_json::to_vec(&response).unwrap();
            async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
        });

        let layer = CostMeterLayer::new(meter.clone());
        let svc = layer.layer(inner);

        let request = test_request("gpt-4");
        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&request).unwrap()))
            .unwrap();
        let resp = svc.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let stats = meter.stats().await;
        assert_eq!(stats.total_requests, 1);
        assert_eq!(stats.provider_requests.get("openai"), Some(&1));
        assert_eq!(stats.provider_tokens.get("openai"), Some(&30));
        assert!(stats.estimated_cost > 0);
    }

    // ===== Sub-module tests =====

    mod auth_layer_tests {
        use super::super::AuthValidator;
        use super::super::auth_layer::AuthLayer;
        use axum::{
            body::Body,
            extract::Request,
            http::{StatusCode, header},
            response::Response,
        };
        use std::convert::Infallible;
        use std::sync::Arc;
        use tower::Layer;
        use tower::ServiceExt;
        use tower::service_fn;

        #[tokio::test]
        async fn test_auth_layer_wrong_key_rejects() {
            let validator = Arc::new(AuthValidator::new(vec!["secret".to_string()], true));
            let layer = AuthLayer::new(validator);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, "wrong-key")
                .body(Body::from("{}"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

            let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(json["error"]["type"], "authentication_error");
        }

        #[tokio::test]
        async fn test_auth_layer_not_required_passes_without_key() {
            let validator = Arc::new(AuthValidator::new(vec!["secret".to_string()], false));
            let layer = AuthLayer::new(validator);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }

        #[tokio::test]
        async fn test_auth_layer_empty_keys_required_rejects_missing() {
            let validator = Arc::new(AuthValidator::new(vec![], true));
            let layer = AuthLayer::new(validator);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        }

        #[tokio::test]
        async fn test_auth_layer_empty_keys_required_accepts_any_key() {
            let validator = Arc::new(AuthValidator::new(vec![], true));
            let layer = AuthLayer::new(validator);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, "any-key-at-all")
                .body(Body::from("{}"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            assert_eq!(&body[..], b"ok");
        }

        #[tokio::test]
        async fn test_auth_layer_multiple_keys_only_matching_passes() {
            let validator = Arc::new(AuthValidator::new(
                vec!["key-a".to_string(), "key-b".to_string()],
                true,
            ));
            let layer = AuthLayer::new(validator);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(header::AUTHORIZATION, "key-a")
                .body(Body::from("{}"))
                .unwrap();
            let resp = svc.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(header::AUTHORIZATION, "key-c")
                .body(Body::from("{}"))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        }

        #[tokio::test]
        async fn test_auth_layer_response_body_contains_error_type() {
            let validator = Arc::new(AuthValidator::new(vec!["real-key".to_string()], true));
            let layer = AuthLayer::new(validator);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(header::AUTHORIZATION, "bad-key")
                .body(Body::from("{}"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

            let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert!(
                json["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("Invalid API key")
            );
        }
    }

    mod cache_layer_tests {
        use super::super::ChatCache;
        use super::super::cache_layer::CacheLayer;
        use super::test_request;
        use crate::types::{ChatRequest, ChatResponse};
        use axum::{
            body::Body,
            extract::Request,
            http::{StatusCode, header::CONTENT_TYPE},
            response::Response,
        };
        use gateway_config::schema::CacheConfig;
        use std::convert::Infallible;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tower::Layer;
        use tower::ServiceExt;
        use tower::service_fn;

        fn chat_response_json() -> String {
            serde_json::to_string(&ChatResponse {
                id: "resp-1".to_string(),
                content: "cached-body".to_string(),
                usage: crate::types::TokenUsage::new(10, 20),
                model: "gpt-4".to_string(),
                provider: "openai".to_string(),
                created_at: chrono::Utc::now(),
            })
            .unwrap()
        }

        #[tokio::test]
        async fn test_cache_layer_get_request_passthrough() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: true,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );
            let layer = CacheLayer::new(cache);

            let inner_called = Arc::new(AtomicUsize::new(0));
            let called = inner_called.clone();
            let inner = service_fn(move |_req: Request| {
                let c = called.clone();
                async move {
                    c.fetch_add(1, Ordering::Relaxed);
                    Ok::<_, Infallible>(Response::new(Body::from("get-response")))
                }
            });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("GET")
                .uri("/chat")
                .body(Body::empty())
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(inner_called.load(Ordering::Relaxed), 1);
        }

        #[tokio::test]
        async fn test_cache_layer_non_json_post_passthrough() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: true,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );
            let layer = CacheLayer::new(cache);

            let inner_called = Arc::new(AtomicUsize::new(0));
            let called = inner_called.clone();
            let inner = service_fn(move |_req: Request| {
                let c = called.clone();
                async move {
                    c.fetch_add(1, Ordering::Relaxed);
                    Ok::<_, Infallible>(Response::new(Body::from("text-response")))
                }
            });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "text/plain")
                .body(Body::from("some text"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(inner_called.load(Ordering::Relaxed), 1);
        }

        #[tokio::test]
        async fn test_cache_layer_invalid_json_passthrough() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: true,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );
            let layer = CacheLayer::new(cache);

            let inner_called = Arc::new(AtomicUsize::new(0));
            let called = inner_called.clone();
            let inner = service_fn(move |_req: Request| {
                let c = called.clone();
                async move {
                    c.fetch_add(1, Ordering::Relaxed);
                    Ok::<_, Infallible>(Response::new(Body::from("inner-response")))
                }
            });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from("not-valid-json"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(inner_called.load(Ordering::Relaxed), 1);
        }

        #[tokio::test]
        async fn test_cache_layer_streaming_not_cached() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: true,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );
            let layer = CacheLayer::new(cache.clone());

            let inner = service_fn(|_req: Request| async {
                let resp_body = chat_response_json();
                Ok::<_, Infallible>(Response::new(Body::from(resp_body)))
            });
            let svc = layer.layer(inner);

            let request = ChatRequest {
                messages: vec![],
                model: "gpt-4".to_string(),
                max_tokens: None,
                temperature: None,
                stream: true,
                provider: None,
                tools: None,
                tool_calls: None,
            };

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            assert!(cache.get(&request).await.is_none());
        }

        #[tokio::test]
        async fn test_cache_layer_error_response_not_cached() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: true,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );
            let layer = CacheLayer::new(cache.clone());

            let inner = service_fn(|_req: Request| async {
                Ok::<_, Infallible>(
                    Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::from("error"))
                        .unwrap(),
                )
            });
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");
            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);

            assert!(cache.get(&request).await.is_none());
        }

        #[tokio::test]
        async fn test_cache_layer_disabled_passthrough() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: false,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );

            let inner_calls = Arc::new(AtomicUsize::new(0));
            let called = inner_calls.clone();
            let inner = service_fn(move |_req: Request| {
                let c = called.clone();
                async move {
                    c.fetch_add(1, Ordering::Relaxed);
                    let resp_body = chat_response_json();
                    Ok::<_, Infallible>(Response::new(Body::from(resp_body)))
                }
            });

            let layer = CacheLayer::new(cache);
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let _ = svc.clone().oneshot(req).await.unwrap();
            assert_eq!(inner_calls.load(Ordering::Relaxed), 1);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let _ = svc.oneshot(req).await.unwrap();
            assert_eq!(inner_calls.load(Ordering::Relaxed), 2);
        }

        #[tokio::test]
        async fn test_cache_layer_caches_valid_response() {
            let cache = Arc::new(
                ChatCache::new(&CacheConfig {
                    enabled: true,
                    ttl_seconds: 60,
                    max_size: 100,
                    ..Default::default()
                })
                .await
                .unwrap(),
            );
            let layer = CacheLayer::new(cache.clone());

            let inner_calls = Arc::new(AtomicUsize::new(0));
            let called = inner_calls.clone();
            let inner = service_fn(move |_req: Request| {
                let c = called.clone();
                async move {
                    c.fetch_add(1, Ordering::Relaxed);
                    let resp_body = chat_response_json();
                    Ok::<_, Infallible>(Response::new(Body::from(resp_body)))
                }
            });
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(inner_calls.load(Ordering::Relaxed), 1);

            assert!(cache.get(&request).await.is_some());

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(inner_calls.load(Ordering::Relaxed), 1);

            let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            assert!(String::from_utf8_lossy(&body).contains("cached-body"));
        }
    }

    mod cost_meter_layer_tests {
        use super::super::cost_meter_layer::CostMeterLayer;
        use super::super::{CostMeter, ProviderName};
        use super::{test_request, test_response};
        use axum::{
            body::Body,
            extract::Request,
            http::{StatusCode, header::CONTENT_TYPE},
            response::Response,
        };
        use gateway_config::schema::{MeteringConfig, MetricType};
        use std::convert::Infallible;
        use std::sync::Arc;
        use tower::Layer;
        use tower::ServiceExt;
        use tower::service_fn;

        #[tokio::test]
        async fn test_cost_meter_layer_get_passthrough() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
            }));
            let layer = CostMeterLayer::new(meter.clone());
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("GET")
                .uri("/chat")
                .body(Body::empty())
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let stats = meter.stats().await;
            assert_eq!(stats.total_requests, 0);
        }

        #[tokio::test]
        async fn test_cost_meter_layer_non_json_post_passthrough() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
            }));
            let layer = CostMeterLayer::new(meter.clone());
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "text/plain")
                .body(Body::from("some text"))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let stats = meter.stats().await;
            assert_eq!(stats.total_requests, 0);
        }

        #[tokio::test]
        async fn test_cost_meter_layer_invalid_json_passthrough() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
            }));
            let layer = CostMeterLayer::new(meter.clone());
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from("not-valid-chat-request"))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let stats = meter.stats().await;
            assert_eq!(stats.total_requests, 0);
        }

        #[tokio::test]
        async fn test_cost_meter_layer_uses_extension_provider() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![
                    MetricType::RequestCount,
                    MetricType::TokenUsage,
                    MetricType::CostEstimate,
                ],
            }));
            let response = test_response();
            let inner = service_fn(move |_req: Request| {
                let bytes = serde_json::to_vec(&response).unwrap();
                async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
            });

            let layer = CostMeterLayer::new(meter.clone());
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");
            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("anthropic".to_string()));

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let stats = meter.stats().await;
            assert_eq!(stats.total_requests, 1);
            assert_eq!(stats.provider_requests.get("anthropic"), Some(&1));
            assert_eq!(stats.provider_requests.get("openai"), None);
            assert!(stats.estimated_cost > 0);
        }

        #[tokio::test]
        async fn test_cost_meter_layer_multiple_requests() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![
                    MetricType::RequestCount,
                    MetricType::TokenUsage,
                    MetricType::CostEstimate,
                ],
            }));
            let response = test_response();
            let inner = service_fn(move |_req: Request| {
                let bytes = serde_json::to_vec(&response).unwrap();
                async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
            });

            let layer = CostMeterLayer::new(meter.clone());
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");

            for _ in 0..2 {
                let req = Request::builder()
                    .method("POST")
                    .uri("/chat")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&request).unwrap()))
                    .unwrap();
                let resp = svc.clone().oneshot(req).await.unwrap();
                assert_eq!(resp.status(), StatusCode::OK);
            }

            let stats = meter.stats().await;
            assert_eq!(stats.total_requests, 2);
            assert_eq!(stats.provider_requests.get("openai"), Some(&2));
            assert_eq!(stats.provider_tokens.get("openai"), Some(&60));
            assert!(stats.estimated_cost > 0);
        }

        #[tokio::test]
        async fn test_cost_meter_layer_disabled_no_recording() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: false,
                metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
            }));
            let response = test_response();
            let inner = service_fn(move |_req: Request| {
                let bytes = serde_json::to_vec(&response).unwrap();
                async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
            });

            let layer = CostMeterLayer::new(meter.clone());
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");
            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let stats = meter.stats().await;
            assert_eq!(stats.total_requests, 0);
            assert_eq!(stats.total_tokens, 0);
            assert_eq!(stats.estimated_cost, 0);
        }

        #[tokio::test]
        async fn test_cost_meter_layer_usage_headers_present_when_enabled() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![
                    MetricType::RequestCount,
                    MetricType::TokenUsage,
                    MetricType::CostEstimate,
                ],
            }));
            let response = test_response();
            let inner = service_fn(move |_req: Request| {
                let bytes = serde_json::to_vec(&response).unwrap();
                async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
            });

            let layer = CostMeterLayer::new(meter.clone());
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");
            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let headers = resp.headers();
            assert!(headers.get("x-tributary-usage-input-tokens").is_some());
            assert!(headers.get("x-tributary-usage-output-tokens").is_some());
            assert!(headers.get("x-tributary-usage-total-tokens").is_some());
            assert!(headers.get("x-tributary-cost-micros").is_some());

            assert_eq!(
                headers
                    .get("x-tributary-usage-input-tokens")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                "10"
            );
            assert_eq!(
                headers
                    .get("x-tributary-usage-output-tokens")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                "20"
            );
            assert_eq!(
                headers
                    .get("x-tributary-usage-total-tokens")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                "30"
            );
        }

        #[tokio::test]
        async fn test_cost_meter_layer_headers_absent_when_disabled() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: false,
                metrics: vec![
                    MetricType::RequestCount,
                    MetricType::TokenUsage,
                    MetricType::CostEstimate,
                ],
            }));
            let response = test_response();
            let inner = service_fn(move |_req: Request| {
                let bytes = serde_json::to_vec(&response).unwrap();
                async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
            });

            let layer = CostMeterLayer::new(meter.clone());
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");
            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let headers = resp.headers();
            assert!(headers.get("x-tributary-usage-input-tokens").is_none());
            assert!(headers.get("x-tributary-usage-output-tokens").is_none());
            assert!(headers.get("x-tributary-usage-total-tokens").is_none());
            assert!(headers.get("x-tributary-cost-micros").is_none());
        }

        #[tokio::test]
        async fn test_cost_meter_layer_cost_header_absent_without_cost_estimate_metric() {
            let meter = Arc::new(CostMeter::new(&MeteringConfig {
                enabled: true,
                metrics: vec![MetricType::RequestCount, MetricType::TokenUsage],
            }));
            let response = test_response();
            let inner = service_fn(move |_req: Request| {
                let bytes = serde_json::to_vec(&response).unwrap();
                async move { Ok::<_, Infallible>(Response::new(Body::from(bytes))) }
            });

            let layer = CostMeterLayer::new(meter.clone());
            let svc = layer.layer(inner);

            let request = test_request("gpt-4");
            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap();
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let headers = resp.headers();
            assert!(headers.get("x-tributary-usage-input-tokens").is_some());
            assert!(headers.get("x-tributary-cost-micros").is_none());
        }
    }

    mod rate_limit_layer_tests {
        use super::super::rate_limit_layer::RateLimitLayer;
        use super::super::{KeyRateLimiter, ProviderName, ProviderRateLimiter};
        use axum::{body::Body, extract::Request, http::StatusCode, response::Response};
        use gateway_config::schema::{ProviderConfig, RateLimitConfig};
        use std::collections::HashMap;
        use std::convert::Infallible;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use tower::Layer;
        use tower::ServiceExt;
        use tower::service_fn;

        #[tokio::test]
        async fn test_rate_limit_no_provider_extension_uses_unknown() {
            let limiter = Arc::new(ProviderRateLimiter::from_config(&HashMap::new()));
            let layer = RateLimitLayer::new(limiter);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();

            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }

        #[tokio::test]
        async fn test_rate_limit_exhaustion_returns_429() {
            let mut providers = HashMap::new();
            providers.insert(
                "openai".to_string(),
                ProviderConfig {
                    api_key: "test".to_string(),
                    base_url: "https://api.openai.com/v1".to_string(),
                    models: vec![],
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
            let limiter = Arc::new(ProviderRateLimiter::from_config(&providers));
            let layer = RateLimitLayer::new(limiter);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("openai".to_string()));
            let resp = svc.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("openai".to_string()));
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);

            assert!(resp.headers().contains_key("retry-after"));

            let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(json["error"]["type"], "rate_limit_exceeded");
        }

        #[tokio::test]
        async fn test_rate_limit_different_providers_independent() {
            let mut providers = HashMap::new();
            providers.insert(
                "openai".to_string(),
                ProviderConfig {
                    api_key: "test".to_string(),
                    base_url: "https://api.openai.com/v1".to_string(),
                    models: vec![],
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
            let limiter = Arc::new(ProviderRateLimiter::from_config(&providers));
            let layer = RateLimitLayer::new(limiter);
            let inner = service_fn(|_req: Request| async { Ok::<_, Infallible>(Response::new(Body::from("ok"))) });
            let svc = layer.layer(inner);

            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("openai".to_string()));
            let resp = svc.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);

            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("anthropic".to_string()));
            let resp = svc.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }

        #[tokio::test]
        async fn test_rate_limit_layer_inner_service_always_called() {
            let mut providers = HashMap::new();
            providers.insert(
                "openai".to_string(),
                ProviderConfig {
                    api_key: "test".to_string(),
                    base_url: "https://api.openai.com/v1".to_string(),
                    models: vec![],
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
            let limiter = Arc::new(ProviderRateLimiter::from_config(&providers));
            let layer = RateLimitLayer::new(limiter);

            let inner_called = Arc::new(AtomicBool::new(false));
            let called = inner_called.clone();
            let inner = service_fn(move |_req: Request| {
                let c = called.clone();
                async move {
                    c.store(true, Ordering::Relaxed);
                    Ok::<_, Infallible>(Response::new(Body::from("ok")))
                }
            });
            let svc = layer.layer(inner);

            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("openai".to_string()));
            let _ = svc.clone().oneshot(req).await.unwrap();

            let mut req = Request::builder()
                .method("POST")
                .uri("/chat")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            req.extensions_mut()
                .insert(ProviderName("openai".to_string()));
            let _ = svc.oneshot(req).await.unwrap();

            assert!(inner_called.load(Ordering::Relaxed));
        }

        #[tokio::test]
        async fn test_key_rate_limiter_no_config_always_passes() {
            let limiter = KeyRateLimiter::from_config(None);
            assert!(limiter.check_rate_limit("any-key").await.is_ok());
        }

        #[tokio::test]
        async fn test_key_rate_limiter_exhaustion_returns_error() {
            let config = Some(RateLimitConfig {
                requests_per_minute: Some(1),
                tokens_per_minute: None,
            });
            let limiter = KeyRateLimiter::from_config(config.as_ref());

            assert!(limiter.check_rate_limit("test-key").await.is_ok());

            let err = limiter.check_rate_limit("test-key").await.unwrap_err();
            assert!(
                matches!(err, crate::error::GatewayError::RateLimitExceeded(_)),
                "expected RateLimitExceeded, got: {:?}",
                err
            );
        }

        #[tokio::test]
        /// 4.3: Rate limit is applied per key ID — two different keys get independent buckets.
        async fn test_key_rate_limiter_independent_buckets_per_key() {
            let config = Some(RateLimitConfig {
                requests_per_minute: Some(1),
                tokens_per_minute: None,
            });
            let limiter = KeyRateLimiter::from_config(config.as_ref());

            // First request for key-a succeeds.
            assert!(limiter.check_rate_limit("key-a").await.is_ok());
            // key-a's bucket is exhausted — second request fails.
            assert!(limiter.check_rate_limit("key-a").await.is_err());

            // key-b has its own independent bucket — first request still succeeds.
            assert!(limiter.check_rate_limit("key-b").await.is_ok());
        }

        #[tokio::test]
        /// Wave 2: governor RPM exhaustion maps to BudgetError::RpmExceeded.
        async fn test_check_key_limits_maps_rpm_exhaustion() {
            let config = Some(RateLimitConfig {
                requests_per_minute: Some(2),
                tokens_per_minute: None,
            });
            let limiter = KeyRateLimiter::from_config(config.as_ref());
            let tracker = crate::key_store::budget::KeyUsageTracker::new();
            let now = chrono::Utc::now();

            assert!(limiter.check_key_limits("vk-1", &tracker, now).is_ok());
            assert!(limiter.check_key_limits("vk-1", &tracker, now).is_ok());

            let err = limiter.check_key_limits("vk-1", &tracker, now).unwrap_err();
            assert!(
                matches!(err, crate::key_store::budget::BudgetError::RpmExceeded),
                "expected RpmExceeded, got: {err:?}"
            );

            // Different key has an independent bucket.
            assert!(limiter.check_key_limits("vk-2", &tracker, now).is_ok());
        }

        #[tokio::test]
        /// Wave 2: TPM/budget denials surface through check_key_limits when
        /// the RPM quota still has room.
        async fn test_check_key_limits_surfaces_tracker_errors() {
            let limiter = KeyRateLimiter::from_config(None); // no RPM limit
            let tracker = crate::key_store::budget::KeyUsageTracker::new();
            let now = chrono::Utc::now();

            // TPM denial.
            tracker.set_key_limits("vk-1", Some(10), None);
            tracker.record_usage("vk-1", 10, 0, now);
            let err = limiter.check_key_limits("vk-1", &tracker, now).unwrap_err();
            assert!(matches!(
                err,
                crate::key_store::budget::BudgetError::TpmExceeded {
                    limit: 10,
                    current: 10,
                    ..
                }
            ));

            // Budget denial.
            tracker.set_key_limits(
                "vk-2",
                None,
                Some(gateway_config::schema::BudgetLimits {
                    max_cost_micros: Some(100),
                    max_tokens: None,
                    max_requests: None,
                }),
            );
            tracker.record_usage("vk-2", 0, 100, now);
            let err = limiter.check_key_limits("vk-2", &tracker, now).unwrap_err();
            assert!(matches!(
                err,
                crate::key_store::budget::BudgetError::BudgetExceeded { .. }
            ));

            // No limits registered → passes.
            assert!(limiter.check_key_limits("vk-3", &tracker, now).is_ok());
        }
    }

    mod rate_limit_backend_tests {
        use super::super::ProviderRateLimiter;
        use crate::cache::MemoryCache;
        use crate::cache::backend::{CacheBackend, CacheError, CacheInstanceConfig, CacheStats, DynCacheBackend};
        use crate::error::GatewayError;
        use bytes::Bytes;
        use gateway_config::schema::{ProviderConfig, RateLimitConfig};
        use std::collections::HashMap;
        use std::sync::Arc;
        use std::time::Duration;

        fn epoch_minute() -> u64 {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
                / 60
        }

        fn provider(rpm: Option<u32>) -> HashMap<String, ProviderConfig> {
            let mut providers = HashMap::new();
            providers.insert(
                "openai".to_string(),
                ProviderConfig {
                    api_key: "test".to_string(),
                    base_url: "https://api.openai.com/v1".to_string(),
                    models: vec![],
                    rate_limit: rpm.map(|requests_per_minute| RateLimitConfig {
                        requests_per_minute: Some(requests_per_minute),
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
            providers
        }

        fn memory_backend() -> DynCacheBackend {
            Arc::new(MemoryCache::new(&CacheInstanceConfig {
                ttl_seconds: 60,
                ..Default::default()
            }))
        }

        /// Test-only backend whose `increment` always errors.
        #[derive(Debug)]
        struct FailingBackend;

        #[async_trait::async_trait]
        impl CacheBackend for FailingBackend {
            async fn get(&self, _key: &str) -> Result<Option<Bytes>, CacheError> {
                Ok(None)
            }

            async fn set(&self, _key: &str, _value: Bytes, _ttl: Option<Duration>) -> Result<(), CacheError> {
                Ok(())
            }

            async fn delete(&self, _key: &str) -> Result<bool, CacheError> {
                Ok(false)
            }

            async fn exists(&self, _key: &str) -> Result<bool, CacheError> {
                Ok(false)
            }

            async fn increment(&self, _key: &str) -> Result<u64, CacheError> {
                Err(CacheError::OperationFailed(
                    "backend unavailable".to_string(),
                ))
            }

            async fn clear(&self) -> Result<(), CacheError> {
                Ok(())
            }

            fn stats(&self) -> CacheStats {
                CacheStats::default()
            }
        }

        #[test]
        fn from_config_has_no_backend() {
            let limiter = ProviderRateLimiter::from_config(&provider(Some(60)));
            assert!(limiter.backend().is_none());
        }

        #[tokio::test]
        async fn backend_allows_exactly_rpm_then_rejects_in_window() {
            // Retry if the fixed 60s window rolls over mid-test (rare).
            for _ in 0..3 {
                let window = epoch_minute();
                let limiter = ProviderRateLimiter::with_backend(&provider(Some(2)), Some(memory_backend()));
                assert!(limiter.backend().is_some());

                let first = limiter.check_rate_limit("openai").await;
                let second = limiter.check_rate_limit("openai").await;
                let third = limiter.check_rate_limit("openai").await;

                if epoch_minute() != window {
                    continue;
                }
                assert!(first.is_ok(), "first call must be allowed");
                assert!(second.is_ok(), "second call must be allowed");
                let err = third.expect_err("third call exceeds rpm=2 in the same window");
                assert!(
                    matches!(err, GatewayError::RateLimitExceeded(_)),
                    "expected RateLimitExceeded, got: {err:?}"
                );
                return;
            }
            panic!("rate-limit window rolled over repeatedly");
        }

        #[tokio::test]
        async fn backend_allows_provider_without_configured_rpm() {
            let limiter = ProviderRateLimiter::with_backend(&provider(None), Some(memory_backend()));
            for _ in 0..5 {
                assert!(limiter.check_rate_limit("openai").await.is_ok());
                assert!(limiter.check_rate_limit("unknown").await.is_ok());
            }
        }

        #[tokio::test]
        async fn backend_error_fails_open() {
            let limiter = ProviderRateLimiter::with_backend(&provider(Some(1)), Some(Arc::new(FailingBackend)));
            // Every increment errors; requests must still be allowed (fail
            // open), even past the configured limit.
            for _ in 0..3 {
                assert!(limiter.check_rate_limit("openai").await.is_ok());
            }
        }
    }
}
