//! Per-key usage limits: requests-per-minute is enforced by
//! [`crate::middleware::KeyRateLimiter`] (governor), while token-per-minute
//! and budget limits live here.
//!
//! Budget periods are the current calendar month in UTC: `YYYY-MM` derived
//! from `now`. A usage counter therefore accumulates for every key within
//! the month it was recorded, and a new month starts with clean counters.
//!
//! The tracker is fully synchronous (`parking_lot::Mutex` internally) and
//! never holds the lock across an `.await`. Timestamps are always passed in
//! explicitly so tests can inject `now`.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Utc};
use gateway_config::schema::BudgetLimits;
use parking_lot::Mutex;

/// TPM window length, matching the requests-per-minute governor quota.
const TPM_WINDOW_SECS: i64 = 60;

/// Drop window/period entries older than this many periods once the map
/// exceeds [`MAX_KEYS`]. Two periods is the smallest horizon that keeps one
/// period of history while bounding per-key memory.
const PRUNE_PERIODS: u32 = 2;

/// Prune opportunistically once a map exceeds this many entries.
const MAX_KEYS: usize = 10_000;

/// One 60-second token window for a single key.
#[derive(Debug)]
struct TpmWindow {
    /// Inclusive start of the fixed 60-second window.
    window_start: i64,
    tokens: u32,
}

/// One budget-period counter set for a single key.
#[derive(Debug, Default, Clone)]
struct PeriodCounters {
    cost_micros: u64,
    tokens: u32,
    requests: u32,
}

/// Fixed 60-second window counter plus budget-period counters for every key
/// seen by the gateway. Limits are registered with
/// [`KeyUsageTracker::set_key_limits`]; unregistered keys carry no limits
/// and always pass [`KeyUsageTracker::check`].
pub struct KeyUsageTracker {
    inner: Mutex<TrackerState>,
}

#[derive(Debug)]
struct TrackerState {
    /// key_id -> current 60-second TPM window.
    tpm: HashMap<String, TpmWindow>,
    /// key_id -> per-calendar-month usage counters.
    periods: HashMap<String, HashMap<u32, PeriodCounters>>,
    /// key_id -> registered limits.
    limits: HashMap<String, KeyLimits>,
}

#[derive(Debug, Clone)]
struct KeyLimits {
    tpm: Option<u32>,
    budget: Option<BudgetLimits>,
}

/// Budget-period counters for a single key; see [`BudgetField`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PeriodUsage {
    pub cost_micros: u64,
    pub tokens: u32,
    pub requests: u32,
}

/// The specific budget dimension that was exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BudgetField {
    MaxCostMicros,
    MaxTokens,
    MaxRequests,
}

impl BudgetField {
    /// Stable snake_case name for error messages and 429 bodies.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MaxCostMicros => "max_cost_micros",
            Self::MaxTokens => "max_tokens",
            Self::MaxRequests => "max_requests",
        }
    }
}

impl std::fmt::Display for BudgetField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a key was denied. Variants are non-exhaustive so the auth middleware
/// can grow new denial reasons without breaking wave-3 callers.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BudgetError {
    #[error("token limit exceeded: {current} tokens in the current window (limit {limit})")]
    TpmExceeded {
        limit: u32,
        current: u32,
        retry_after_secs: u64,
    },

    #[error("budget exceeded: {field} usage {current} this month reached limit {limit}")]
    BudgetExceeded {
        field: BudgetField,
        limit: u64,
        current: u64,
    },

    #[error("requests-per-minute limit exceeded for this key")]
    RpmExceeded,
}

impl BudgetError {
    /// Seconds until the client may retry: until the TPM window ends for
    /// [`BudgetError::TpmExceeded`]; budget and RPM denials have no short
    /// cooldown, so they report `0` (the caller may map `0` to its own
    /// `Retry-After` default).
    pub fn retry_after_secs(&self) -> u64 {
        match self {
            Self::TpmExceeded {
                retry_after_secs, ..
            } => *retry_after_secs,
            Self::BudgetExceeded { .. } | Self::RpmExceeded => 0,
        }
    }
}

impl KeyUsageTracker {
    /// Create an empty tracker.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(TrackerState {
                tpm: HashMap::new(),
                periods: HashMap::new(),
                limits: HashMap::new(),
            }),
        }
    }

    /// Register the enforceable limits for a key. `None` for either limit
    /// means that dimension is unconstrained.
    pub fn set_key_limits(&self, key_id: &str, tpm: Option<u32>, budget: Option<BudgetLimits>) {
        self.inner
            .lock()
            .limits
            .insert(key_id.to_string(), KeyLimits { tpm, budget });
    }

    /// Drop all state for a key (called on revoke).
    pub fn clear_key(&self, key_id: &str) {
        let mut state = self.inner.lock();
        state.tpm.remove(key_id);
        state.periods.remove(key_id);
        state.limits.remove(key_id);
    }

    /// Accumulate usage for a key: token count into the current fixed
    /// 60-second TPM window, and cost/tokens/requests into the budget-period
    /// counters for `now`'s calendar month (UTC). Every call also counts as
    /// one request.
    pub fn record_usage(&self, key_id: &str, tokens: u32, cost_micros: u64, now: DateTime<Utc>) {
        let ts = now.timestamp();
        let period = Self::period_key(now);
        let mut state = self.inner.lock();

        if state.tpm.len() >= MAX_KEYS {
            Self::prune_windows(&mut state.tpm, ts);
        }
        if state.periods.len() >= MAX_KEYS {
            Self::prune_periods(&mut state.periods, now);
        }

        // TPM: rotate the fixed window if `now` has moved past its start.
        {
            let window = state
                .tpm
                .entry(key_id.to_string())
                .or_insert_with(|| TpmWindow {
                    window_start: ts - (ts % TPM_WINDOW_SECS),
                    tokens: 0,
                });
            if ts >= window.window_start + TPM_WINDOW_SECS {
                window.window_start = ts - (ts % TPM_WINDOW_SECS);
                window.tokens = 0;
            }
            window.tokens = window.tokens.saturating_add(tokens);
        }

        // Budget period: accumulate into the current calendar month.
        let counters = state
            .periods
            .entry(key_id.to_string())
            .or_default()
            .entry(period)
            .or_default();
        counters.cost_micros = counters.cost_micros.saturating_add(cost_micros);
        counters.tokens = counters.tokens.saturating_add(tokens);
        counters.requests = counters.requests.saturating_add(1);
    }

    /// Check whether the key is within its registered TPM and budget limits.
    ///
    /// No registered limits, or no limits set for a registered key, means
    /// `Ok(())`. TPM is checked first; a TPM denial is reported even when a
    /// budget would also be exceeded. A dimension is exceeded once current
    /// usage `>=` its limit (the request that reaches the limit completes;
    /// the next one is denied).
    pub fn check(&self, key_id: &str, now: DateTime<Utc>) -> Result<(), BudgetError> {
        let ts = now.timestamp();
        let period = Self::period_key(now);
        let state = self.inner.lock();

        let Some(limits) = state.limits.get(key_id) else {
            return Ok(());
        };

        if let Some(tpm_limit) = limits.tpm {
            let (current, window_end) = match state.tpm.get(key_id) {
                Some(window) if ts < window.window_start + TPM_WINDOW_SECS => {
                    (window.tokens, window.window_start + TPM_WINDOW_SECS)
                }
                _ => (0, ts - (ts % TPM_WINDOW_SECS) + TPM_WINDOW_SECS),
            };
            if current >= tpm_limit {
                let retry_after_secs = (window_end - ts).max(0) as u64;
                return Err(BudgetError::TpmExceeded {
                    limit: tpm_limit,
                    current,
                    retry_after_secs,
                });
            }
        }

        if let Some(budget) = &limits.budget {
            let usage = state
                .periods
                .get(key_id)
                .and_then(|periods| periods.get(&period))
                .cloned()
                .unwrap_or_default();
            if let Some(max_cost_micros) = budget.max_cost_micros
                && usage.cost_micros >= max_cost_micros
            {
                return Err(BudgetError::BudgetExceeded {
                    field: BudgetField::MaxCostMicros,
                    limit: max_cost_micros,
                    current: usage.cost_micros,
                });
            }
            if let Some(max_tokens) = budget.max_tokens
                && usage.tokens >= max_tokens
            {
                return Err(BudgetError::BudgetExceeded {
                    field: BudgetField::MaxTokens,
                    limit: max_tokens as u64,
                    current: usage.tokens as u64,
                });
            }
            if let Some(max_requests) = budget.max_requests
                && usage.requests >= max_requests
            {
                return Err(BudgetError::BudgetExceeded {
                    field: BudgetField::MaxRequests,
                    limit: max_requests as u64,
                    current: usage.requests as u64,
                });
            }
        }

        Ok(())
    }

    /// Usage counters for the calendar month containing `now`; all-zero for
    /// a key with no recorded usage in that period.
    pub fn period_usage(&self, key_id: &str, now: DateTime<Utc>) -> PeriodUsage {
        let period = Self::period_key(now);
        let state = self.inner.lock();
        state
            .periods
            .get(key_id)
            .and_then(|periods| periods.get(&period))
            .map(|c| PeriodUsage {
                cost_micros: c.cost_micros,
                tokens: c.tokens,
                requests: c.requests,
            })
            .unwrap_or_default()
    }

    /// Calendar-month key (`YYYY-MM`, UTC) for `now`.
    fn period_key(now: DateTime<Utc>) -> u32 {
        u32::try_from(now.year()).unwrap_or_default() * 100 + now.month()
    }

    /// Calendar-month key `n` months before `now` (year-boundary safe).
    fn months_ago(now: DateTime<Utc>, n: u32) -> u32 {
        let total = now.year() * 12 + (i32::try_from(now.month()).unwrap_or_default() - 1)
            - i32::try_from(n).unwrap_or_default();
        let year = total.div_euclid(12);
        let month = total.rem_euclid(12) + 1;
        u32::try_from(year).unwrap_or_default() * 100 + u32::try_from(month).unwrap_or_default()
    }

    /// Drop TPM windows whose start is older than two periods relative to
    /// `now_ts`. Keeps at least the newest window per key so a hot key
    /// cannot evict itself.
    fn prune_windows(windows: &mut HashMap<String, TpmWindow>, now_ts: i64) {
        let cutoff = now_ts - i64::from(PRUNE_PERIODS) * TPM_WINDOW_SECS;
        windows.retain(|_, w| w.window_start >= cutoff);
    }

    /// Drop budget-period entries older than two calendar months relative
    /// to `now`.
    fn prune_periods(periods: &mut HashMap<String, HashMap<u32, PeriodCounters>>, now: DateTime<Utc>) {
        let cutoff = Self::months_ago(now, PRUNE_PERIODS);
        periods.retain(|_, by_period| {
            by_period.retain(|period, _| *period >= cutoff);
            !by_period.is_empty()
        });
    }
}

impl Default for KeyUsageTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn ts(y: i32, m: u32, d: u32, h: u32, min: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, s).unwrap()
    }

    fn budget(max_cost_micros: Option<u64>, max_tokens: Option<u32>, max_requests: Option<u32>) -> BudgetLimits {
        BudgetLimits {
            max_cost_micros,
            max_tokens,
            max_requests,
        }
    }

    #[test]
    fn test_no_limits_is_ok() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.record_usage("k1", 1_000_000, 9_999_999_999, now);
        assert!(tracker.check("k1", now).is_ok());
        assert!(tracker.check("never-seen", now).is_ok());
    }

    #[test]
    fn test_within_budget_is_ok() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("k1", None, Some(budget(Some(1_000), Some(100), Some(10))));

        tracker.record_usage("k1", 50, 999, now);
        assert!(tracker.check("k1", now).is_ok());
    }

    #[test]
    fn test_budget_cost_exceeded() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("k1", None, Some(budget(Some(1_000), None, None)));

        tracker.record_usage("k1", 10, 999, now);
        assert!(tracker.check("k1", now).is_ok());

        tracker.record_usage("k1", 10, 1, now);
        let err = tracker.check("k1", now).unwrap_err();
        match err {
            BudgetError::BudgetExceeded {
                field,
                limit,
                current,
            } => {
                assert_eq!(field, BudgetField::MaxCostMicros);
                assert_eq!(limit, 1_000);
                assert_eq!(current, 1_000);
            }
            other => panic!("expected BudgetExceeded, got {other:?}"),
        }
    }

    #[test]
    fn test_budget_tokens_exceeded() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("k1", None, Some(budget(None, Some(100), None)));

        tracker.record_usage("k1", 99, 0, now);
        assert!(tracker.check("k1", now).is_ok());

        tracker.record_usage("k1", 1, 0, now);
        match tracker.check("k1", now).unwrap_err() {
            BudgetError::BudgetExceeded {
                field,
                limit,
                current,
            } => {
                assert_eq!(field, BudgetField::MaxTokens);
                assert_eq!(limit, 100);
                assert_eq!(current, 100);
            }
            other => panic!("expected BudgetExceeded, got {other:?}"),
        }
    }

    #[test]
    fn test_budget_requests_exceeded() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("k1", None, Some(budget(None, None, Some(2))));

        tracker.record_usage("k1", 1, 0, now);
        assert!(tracker.check("k1", now).is_ok());

        tracker.record_usage("k1", 1, 0, now);
        match tracker.check("k1", now).unwrap_err() {
            BudgetError::BudgetExceeded {
                field,
                limit,
                current,
            } => {
                assert_eq!(field, BudgetField::MaxRequests);
                assert_eq!(limit, 2);
                assert_eq!(current, 2);
            }
            other => panic!("expected BudgetExceeded, got {other:?}"),
        }
    }

    #[test]
    fn test_tpm_exceeded_then_clears_after_window() {
        let tracker = KeyUsageTracker::new();
        let start = ts(2026, 10, 3, 12, 0, 30);
        tracker.set_key_limits("k1", Some(100), None);

        tracker.record_usage("k1", 100, 0, start);
        let err = tracker.check("k1", start).unwrap_err();
        match err {
            BudgetError::TpmExceeded {
                limit,
                current,
                retry_after_secs,
            } => {
                assert_eq!(limit, 100);
                assert_eq!(current, 100);
                // Window ends at 12:01:00; 30s remain.
                assert_eq!(retry_after_secs, 30);
            }
            other => panic!("expected TpmExceeded, got {other:?}"),
        }
        assert_eq!(err.retry_after_secs(), 30);

        // Same window: still blocked.
        assert!(tracker.check("k1", ts(2026, 10, 3, 12, 0, 59)).is_err());

        // Next window: fresh counter, passes.
        let next = ts(2026, 10, 3, 12, 1, 1);
        assert!(tracker.check("k1", next).is_ok());
    }

    #[test]
    fn test_tpm_and_budget_are_independent_keys() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("a", Some(50), None);
        tracker.set_key_limits("b", None, Some(budget(None, None, Some(2))));

        tracker.record_usage("a", 50, 0, now);
        tracker.record_usage("b", 1, 0, now);

        assert!(matches!(
            tracker.check("a", now),
            Err(BudgetError::TpmExceeded { .. })
        ));
        // One of two allowed requests used — still within budget.
        assert!(tracker.check("b", now).is_ok());
    }

    #[test]
    fn test_month_boundary_period_keying() {
        let tracker = KeyUsageTracker::new();
        tracker.set_key_limits("k1", None, Some(budget(None, None, Some(3))));

        // Last second of September: first request of that month.
        let sept = ts(2026, 9, 30, 23, 59, 59);
        tracker.record_usage("k1", 1, 0, sept);
        assert!(tracker.check("k1", sept).is_ok());

        // First seconds of October: new month, counter starts fresh.
        let oct = ts(2026, 10, 1, 0, 0, 0);
        tracker.record_usage("k1", 1, 0, oct);
        assert!(tracker.check("k1", oct).is_ok());
        tracker.record_usage("k1", 1, 0, ts(2026, 10, 1, 0, 0, 1));
        tracker.record_usage("k1", 1, 0, ts(2026, 10, 1, 0, 0, 2));

        // October reached its 3-request budget; September is untouched.
        let oct_end = ts(2026, 10, 1, 0, 0, 2);
        match tracker.check("k1", oct_end).unwrap_err() {
            BudgetError::BudgetExceeded {
                field,
                limit,
                current,
            } => {
                assert_eq!(field, BudgetField::MaxRequests);
                assert_eq!(limit, 3);
                assert_eq!(current, 3);
            }
            other => panic!("expected BudgetExceeded, got {other:?}"),
        }
        assert!(tracker.check("k1", sept).is_ok());

        assert_eq!(tracker.period_usage("k1", sept).requests, 1);
        assert_eq!(tracker.period_usage("k1", oct_end).requests, 3);
    }

    #[test]
    fn test_clear_key_removes_state() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("k1", Some(1), None);
        tracker.record_usage("k1", 5, 0, now);
        assert!(tracker.check("k1", now).is_err());

        tracker.clear_key("k1");
        assert!(tracker.check("k1", now).is_ok());
        assert_eq!(tracker.period_usage("k1", now), PeriodUsage::default());
    }

    #[test]
    fn test_update_limits_overwrites() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);
        tracker.set_key_limits("k1", Some(5), None);
        tracker.record_usage("k1", 10, 0, now);
        assert!(tracker.check("k1", now).is_err());

        tracker.set_key_limits("k1", Some(100), None);
        assert!(tracker.check("k1", now).is_ok());
    }

    #[test]
    fn test_error_display_and_retry_after() {
        let tpm_err = BudgetError::TpmExceeded {
            limit: 10,
            current: 12,
            retry_after_secs: 42,
        };
        assert!(tpm_err.to_string().contains("token limit exceeded"));
        assert_eq!(tpm_err.retry_after_secs(), 42);

        let budget_err = BudgetError::BudgetExceeded {
            field: BudgetField::MaxCostMicros,
            limit: 100,
            current: 150,
        };
        assert!(budget_err.to_string().contains("budget exceeded"));
        assert!(budget_err.to_string().contains("max_cost_micros"));
        assert_eq!(budget_err.retry_after_secs(), 0);

        let rpm_err = BudgetError::RpmExceeded;
        assert!(rpm_err.to_string().contains("requests-per-minute"));
        assert_eq!(rpm_err.retry_after_secs(), 0);
    }

    #[test]
    fn test_saturating_arithmetic_on_overflow() {
        let tracker = KeyUsageTracker::new();
        let now = ts(2026, 10, 3, 12, 0, 0);

        tracker.record_usage("k1", u32::MAX, u64::MAX, now);
        tracker.record_usage("k1", u32::MAX, u64::MAX, now);

        // Saturated, not wrapped.
        let usage = tracker.period_usage("k1", now);
        assert_eq!(usage.cost_micros, u64::MAX);
        assert_eq!(usage.tokens, u32::MAX);
        assert_eq!(usage.requests, 2);

        // No limits registered → still passes despite saturated usage.
        assert!(tracker.check("k1", now).is_ok());
    }

    #[test]
    fn test_prune_windows_drops_stale_entries() {
        let mut windows = HashMap::new();
        windows.insert(
            "hot".to_string(),
            TpmWindow {
                window_start: 300,
                tokens: 5,
            },
        );
        windows.insert(
            "stale1".to_string(),
            TpmWindow {
                window_start: 100,
                tokens: 5,
            },
        );
        windows.insert(
            "stale2".to_string(),
            TpmWindow {
                window_start: 50,
                tokens: 5,
            },
        );

        // cutoff = 300 - 2*60 = 180 → only the active window survives.
        KeyUsageTracker::prune_windows(&mut windows, 300);
        assert_eq!(windows.len(), 1);
        assert!(windows.contains_key("hot"));
    }

    #[test]
    fn test_prune_periods_year_boundary() {
        let mut periods: HashMap<String, HashMap<u32, PeriodCounters>> = HashMap::new();
        periods.insert(
            "a".to_string(),
            HashMap::from([
                (202510, PeriodCounters::default()),
                (202512, PeriodCounters::default()),
            ]),
        );
        periods.insert(
            "b".to_string(),
            HashMap::from([(202511, PeriodCounters::default())]),
        );

        // now = 2026-01 → cutoff = 202511; older months dropped across the
        // year boundary.
        KeyUsageTracker::prune_periods(&mut periods, ts(2026, 1, 15, 0, 0, 0));
        assert!(!periods["a"].contains_key(&202510));
        assert!(periods["a"].contains_key(&202512));
        assert!(periods["b"].contains_key(&202511));
    }
}
