//! Usage telemetry — aggregated, anonymized usage tracking.
//!
//! Tracks per-provider request counts, token usage, and per-feature adoption
//! with daily granularity. All data stays in memory; storage backends
//! (Postgres, ClickHouse, S3, OTLP) are additive later.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{debug, info};

use gateway_config::schema::UsageTelemetryConfig;

pub mod vendor_sender;

// ── Public types ───────────────────────────────────────────────────────

/// Aggregated usage statistics returned by the admin API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageStats {
    /// Whether telemetry collection is enabled.
    pub enabled: bool,
    /// Per-provider totals (all time).
    pub provider_usage: HashMap<String, ProviderUsage>,
    /// Daily breakdown (last N days).
    pub daily: Vec<DailyUsage>,
    /// Per-feature usage (if feature tracking is configured).
    pub features: HashMap<String, FeatureUsage>,
    /// Total requests across all providers.
    pub total_requests: u64,
    /// Total tokens across all providers.
    pub total_tokens: u64,
    /// Total cost in micros (placeholder: 0 until cost tracking wired).
    pub total_cost: u64,
    /// Per-model breakdown (model name → request/token/cost totals).
    pub by_model: HashMap<String, ModelUsage>,
}

/// Per-model usage breakdown.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelUsage {
    pub requests: u64,
    pub tokens: u64,
    pub cost: u64,
}

/// Per-provider usage totals.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderUsage {
    pub request_count: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub error_count: u64,
}

/// A single day's aggregated usage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyUsage {
    /// ISO date string (YYYY-MM-DD).
    pub date: String,
    /// Per-provider usage for this day.
    pub providers: HashMap<String, ProviderUsage>,
    /// Total requests across all providers.
    pub total_requests: u64,
    /// Total tokens across all providers.
    pub total_tokens: u64,
}

/// Per-feature usage statistics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FeatureUsage {
    pub flag_name: String,
    pub request_count: u64,
    pub error_count: u64,
    pub adoption_rate: f64,
}

// ── Internal daily key ─────────────────────────────────────────────────

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
struct DayKey(NaiveDate);

impl DayKey {
    fn today() -> Self {
        Self(chrono::Utc::now().date_naive())
    }

    fn as_str(&self) -> String {
        self.0.format("%Y-%m-%d").to_string()
    }
}

// ── UsageTelemetry tracker ─────────────────────────────────────────────

/// In-memory usage telemetry tracker.
///
/// Safe to share via `Arc<UsageTelemetry>` — all mutation goes through
/// atomics or `RwLock`.
pub struct UsageTelemetry {
    enabled: bool,
    retention_days: u32,

    // All-time per-provider aggregates
    provider_requests: RwLock<HashMap<String, AtomicU64>>,
    provider_prompt_tokens: RwLock<HashMap<String, AtomicU64>>,
    provider_completion_tokens: RwLock<HashMap<String, AtomicU64>>,
    provider_errors: RwLock<HashMap<String, AtomicU64>>,

    // Daily per-provider aggregates (keyed by DayKey → provider → AtomicU64)
    daily_requests: RwLock<HashMap<DayKey, HashMap<String, AtomicU64>>>,
    daily_tokens: RwLock<HashMap<DayKey, HashMap<String, AtomicU64>>>,

    // Feature tracking
    feature_request_count: RwLock<HashMap<String, AtomicU64>>,
    feature_error_count: RwLock<HashMap<String, AtomicU64>>,
}

impl UsageTelemetry {
    /// Create a new tracker from configuration.
    pub fn new(config: &UsageTelemetryConfig) -> Self {
        info!(
            "Usage telemetry initialized: enabled={}, retention={}d, features={}",
            config.enabled,
            config.retention_days,
            config.features.len()
        );
        Self {
            enabled: config.enabled,
            retention_days: config.retention_days,
            provider_requests: RwLock::new(HashMap::new()),
            provider_prompt_tokens: RwLock::new(HashMap::new()),
            provider_completion_tokens: RwLock::new(HashMap::new()),
            provider_errors: RwLock::new(HashMap::new()),
            daily_requests: RwLock::new(HashMap::new()),
            daily_tokens: RwLock::new(HashMap::new()),
            feature_request_count: RwLock::new(HashMap::new()),
            feature_error_count: RwLock::new(HashMap::new()),
        }
    }

    /// Record a completed request for a provider.
    pub async fn record_request(&self, provider: &str, prompt_tokens: u64, completion_tokens: u64) {
        if !self.enabled {
            return;
        }

        let total = prompt_tokens + completion_tokens;
        let day = DayKey::today();

        // All-time aggregates
        inc_atomic_map(&self.provider_requests, provider).await;
        inc_atomic_map_by(&self.provider_prompt_tokens, provider, prompt_tokens).await;
        inc_atomic_map_by(
            &self.provider_completion_tokens,
            provider,
            completion_tokens,
        )
        .await;

        // Daily aggregates
        inc_daily_map(&self.daily_requests, day.clone(), provider).await;
        inc_daily_map_by(&self.daily_tokens, day, provider, total).await;

        debug!(
            "Usage telemetry: recorded request for '{}': {} tokens",
            provider, total
        );
    }

    /// Record an error for a provider.
    pub async fn record_error(&self, provider: &str) {
        if !self.enabled {
            return;
        }
        inc_atomic_map(&self.provider_errors, provider).await;
    }

    /// Record a feature flag evaluation.
    pub async fn record_feature(&self, feature: &str) {
        if !self.enabled {
            return;
        }
        inc_atomic_map(&self.feature_request_count, feature).await;
    }

    /// Record a feature flag error.
    pub async fn record_feature_error(&self, feature: &str) {
        if !self.enabled {
            return;
        }
        inc_atomic_map(&self.feature_error_count, feature).await;
    }

    /// Get current usage statistics.
    pub async fn stats(&self) -> UsageStats {
        let provider_requests = read_map(&self.provider_requests).await;
        let provider_prompt = read_map(&self.provider_prompt_tokens).await;
        let provider_completion = read_map(&self.provider_completion_tokens).await;
        let provider_errors = read_map(&self.provider_errors).await;

        // Merge per-provider stats
        let mut provider_usage = HashMap::new();
        let all_providers: std::collections::HashSet<_> = provider_requests
            .keys()
            .chain(provider_prompt.keys())
            .chain(provider_errors.keys())
            .collect();

        for provider in all_providers {
            provider_usage.insert(
                provider.clone(),
                ProviderUsage {
                    request_count: provider_requests.get(provider).copied().unwrap_or(0),
                    prompt_tokens: provider_prompt.get(provider).copied().unwrap_or(0),
                    completion_tokens: provider_completion.get(provider).copied().unwrap_or(0),
                    total_tokens: provider_prompt.get(provider).copied().unwrap_or(0)
                        + provider_completion.get(provider).copied().unwrap_or(0),
                    error_count: provider_errors.get(provider).copied().unwrap_or(0),
                },
            );
        }

        // Build daily breakdown (last retention_days)
        let daily = self.build_daily_usage().await;

        // Feature usage
        let feature_requests = read_map(&self.feature_request_count).await;
        let feature_errors = read_map(&self.feature_error_count).await;
        let features: HashMap<String, FeatureUsage> = feature_requests
            .iter()
            .map(|(name, count)| {
                (
                    name.clone(),
                    FeatureUsage {
                        flag_name: name.clone(),
                        request_count: *count,
                        error_count: feature_errors.get(name).copied().unwrap_or(0),
                        adoption_rate: 0.0, // TODO: compute from unique users when user tracking is added
                    },
                )
            })
            .collect();

        // Compute totals
        let total_requests: u64 = provider_usage.values().map(|p| p.request_count).sum();
        let total_tokens: u64 = provider_usage.values().map(|p| p.total_tokens).sum();

        // by_model: aggregate from daily data (provider names used as model proxy)
        let mut by_model: HashMap<String, ModelUsage> = HashMap::new();
        for day in &daily {
            for (provider, usage) in &day.providers {
                let entry = by_model.entry(provider.clone()).or_default();
                entry.requests += usage.request_count;
                entry.tokens += usage.total_tokens;
            }
        }

        UsageStats {
            enabled: self.enabled,
            provider_usage,
            daily,
            features,
            total_requests,
            total_tokens,
            total_cost: 0,
            by_model,
        }
    }

    /// Build the daily usage breakdown, respecting retention.
    async fn build_daily_usage(&self) -> Vec<DailyUsage> {
        let requests = self.daily_requests.read().await;
        let tokens = self.daily_tokens.read().await;

        let cutoff = chrono::Utc::now().date_naive() - chrono::Duration::days(self.retention_days as i64);

        let mut daily: Vec<DailyUsage> = requests
            .iter()
            .filter(|(key, _)| key.0 >= cutoff)
            .map(|(key, provider_reqs)| {
                let provider_tokens_ref = tokens.get(key);

                let mut providers = HashMap::new();
                let mut total_requests = 0u64;
                let mut total_tokens = 0u64;

                for (provider, req_atomic) in provider_reqs {
                    let rc = req_atomic.load(Ordering::Relaxed);
                    let tc = provider_tokens_ref
                        .and_then(|m| m.get(provider))
                        .map(|a| a.load(Ordering::Relaxed))
                        .unwrap_or(0);

                    providers.insert(
                        provider.clone(),
                        ProviderUsage {
                            request_count: rc,
                            prompt_tokens: 0, // daily per-type breakdown not tracked yet
                            completion_tokens: 0,
                            total_tokens: tc,
                            error_count: 0,
                        },
                    );
                    total_requests += rc;
                    total_tokens += tc;
                }

                DailyUsage {
                    date: key.as_str(),
                    providers,
                    total_requests,
                    total_tokens,
                }
            })
            .collect();

        daily.sort_by(|a, b| b.date.cmp(&a.date)); // newest first
        daily
    }

    /// Check if telemetry is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

// ── Helpers ────────────────────────────────────────────────────────────

/// Increment a counter in a `HashMap<String, AtomicU64>` by 1, creating the entry if absent.
async fn inc_atomic_map(map: &RwLock<HashMap<String, AtomicU64>>, key: &str) {
    let mut guard = map.write().await;
    guard
        .entry(key.to_string())
        .or_insert_with(|| AtomicU64::new(0))
        .fetch_add(1, Ordering::Relaxed);
}

/// Increment a counter in a `HashMap<String, AtomicU64>` by `amount`.
async fn inc_atomic_map_by(map: &RwLock<HashMap<String, AtomicU64>>, key: &str, amount: u64) {
    let mut guard = map.write().await;
    guard
        .entry(key.to_string())
        .or_insert_with(|| AtomicU64::new(0))
        .fetch_add(amount, Ordering::Relaxed);
}

/// Increment a counter in a nested `HashMap<DayKey, HashMap<String, AtomicU64>>`.
async fn inc_daily_map(map: &RwLock<HashMap<DayKey, HashMap<String, AtomicU64>>>, day: DayKey, provider: &str) {
    let mut guard = map.write().await;
    let day_map = guard.entry(day).or_insert_with(HashMap::new);
    day_map
        .entry(provider.to_string())
        .or_insert_with(|| AtomicU64::new(0))
        .fetch_add(1, Ordering::Relaxed);
}

/// Increment a counter in a nested daily map by `amount`.
async fn inc_daily_map_by(
    map: &RwLock<HashMap<DayKey, HashMap<String, AtomicU64>>>,
    day: DayKey,
    provider: &str,
    amount: u64,
) {
    let mut guard = map.write().await;
    let day_map = guard.entry(day).or_insert_with(HashMap::new);
    day_map
        .entry(provider.to_string())
        .or_insert_with(|| AtomicU64::new(0))
        .fetch_add(amount, Ordering::Relaxed);
}

/// Read all values from a `HashMap<String, AtomicU64>` as `HashMap<String, u64>`.
async fn read_map(map: &RwLock<HashMap<String, AtomicU64>>) -> HashMap<String, u64> {
    let guard = map.read().await;
    guard
        .iter()
        .map(|(k, v)| (k.clone(), v.load(Ordering::Relaxed)))
        .collect()
}

#[cfg(test)]
mod tests {
    use gateway_config::schema::{FeatureTrackingConfig, UsageTelemetryConfig};

    use super::*;

    pub(crate) fn test_config(enabled: bool) -> UsageTelemetryConfig {
        UsageTelemetryConfig {
            enabled,
            flush_interval_secs: 60,
            retention_days: 90,
            features: vec![FeatureTrackingConfig {
                name: "new_streaming".to_string(),
                track_usage: true,
                track_adoption: false,
            }],
            vendor_endpoint: Default::default(),
        }
    }

    #[tokio::test]
    async fn test_disabled_telemetry_records_nothing() {
        let telemetry = UsageTelemetry::new(&test_config(false));

        telemetry.record_request("openai", 100, 50).await;
        telemetry.record_error("openai").await;
        telemetry.record_feature("new_streaming").await;

        let stats = telemetry.stats().await;
        assert!(!stats.enabled);
        assert!(stats.provider_usage.is_empty());
        assert!(stats.features.is_empty());
    }

    #[tokio::test]
    async fn test_record_request_aggregates() {
        let telemetry = UsageTelemetry::new(&test_config(true));

        telemetry.record_request("openai", 100, 50).await;
        telemetry.record_request("openai", 200, 100).await;
        telemetry.record_request("anthropic", 50, 25).await;

        let stats = telemetry.stats().await;
        assert!(stats.enabled);

        let openai = stats.provider_usage.get("openai").unwrap();
        assert_eq!(openai.request_count, 2);
        assert_eq!(openai.prompt_tokens, 300);
        assert_eq!(openai.completion_tokens, 150);
        assert_eq!(openai.total_tokens, 450);

        let anthropic = stats.provider_usage.get("anthropic").unwrap();
        assert_eq!(anthropic.request_count, 1);
        assert_eq!(anthropic.total_tokens, 75);
    }

    #[tokio::test]
    async fn test_record_error() {
        let telemetry = UsageTelemetry::new(&test_config(true));

        telemetry.record_request("openai", 10, 5).await;
        telemetry.record_error("openai").await;
        telemetry.record_error("openai").await;

        let stats = telemetry.stats().await;
        let openai = stats.provider_usage.get("openai").unwrap();
        assert_eq!(openai.error_count, 2);
    }

    #[tokio::test]
    async fn test_feature_tracking() {
        let telemetry = UsageTelemetry::new(&test_config(true));

        telemetry.record_feature("new_streaming").await;
        telemetry.record_feature("new_streaming").await;
        telemetry.record_feature_error("new_streaming").await;

        let stats = telemetry.stats().await;
        let feature = stats.features.get("new_streaming").unwrap();
        assert_eq!(feature.request_count, 2);
        assert_eq!(feature.error_count, 1);
    }

    #[tokio::test]
    async fn test_daily_breakdown() {
        let telemetry = UsageTelemetry::new(&test_config(true));

        telemetry.record_request("openai", 100, 50).await;
        telemetry.record_request("anthropic", 200, 100).await;

        let stats = telemetry.stats().await;
        assert_eq!(stats.daily.len(), 1);

        let today = &stats.daily[0];
        assert_eq!(today.total_requests, 2);
        assert_eq!(today.total_tokens, 450);
        assert!(today.providers.contains_key("openai"));
        assert!(today.providers.contains_key("anthropic"));
    }

    #[tokio::test]
    async fn test_stats_empty_when_no_data() {
        let telemetry = UsageTelemetry::new(&test_config(true));

        let stats = telemetry.stats().await;
        assert!(stats.enabled);
        assert!(stats.provider_usage.is_empty());
        assert!(stats.daily.is_empty());
        assert!(stats.features.is_empty());
    }
}
