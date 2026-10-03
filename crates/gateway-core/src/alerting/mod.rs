//! Anomaly alerting: sliding-window cost-spike and error-rate detection
//! with pluggable alert channels (webhook, log).
//!
//! [`AlertingEngine`] aggregates per-request [`Sample`]s into a sliding
//! window and [`evaluate`](AlertingEngine::evaluate)s two anomaly kinds:
//! [`AlertKind::CostSpike`] (current half-window cost vs. prior baseline
//! half) and [`AlertKind::ErrorRate`] (error fraction of the full window).
//! Delivery is pluggable via [`AlertChannel`] implementations selected by
//! [`select_channel`].

mod channel;

pub use channel::{AlertChannel, ChannelError, LogChannel, WebhookChannel, dispatch, select_channel};

use chrono::{DateTime, TimeDelta, Utc};
use gateway_config::schema::AlertingConfig;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

/// A single observed request outcome fed into the alerting engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    /// Total cost of the request in micros.
    pub cost_micros: u64,
    /// Whether the request resulted in an error.
    pub is_error: bool,
    /// When the request completed.
    pub at: DateTime<Utc>,
}

/// Aggregate statistics for a window of samples.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowStats {
    /// Number of requests observed in the window.
    pub requests: u64,
    /// Number of errored requests observed in the window.
    pub errors: u64,
    /// Total cost in micros observed in the window.
    pub cost_micros: u64,
    /// Inclusive start of the window.
    pub window_start: DateTime<Utc>,
    /// Inclusive end of the window.
    pub window_end: DateTime<Utc>,
}

/// The kind of anomaly detected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum AlertKind {
    /// Current half-window cost significantly exceeds the prior baseline
    /// half-window cost.
    CostSpike {
        /// Total cost of the baseline half-window in micros.
        baseline_cost_micros: u64,
        /// Total cost of the current half-window in micros.
        current_cost_micros: u64,
        /// Percent over the baseline: `(current - baseline) * 100 / baseline`.
        percent_over: u32,
    },
    /// Error fraction of the full window meets or exceeds the configured
    /// threshold.
    ErrorRate {
        /// Errored requests in the window.
        errors: u64,
        /// Total requests in the window.
        requests: u64,
        /// Error percent: `errors * 100 / requests`.
        percent: u32,
    },
}

/// A detected anomaly, carrying the window it was computed from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    /// Which anomaly fired.
    pub kind: AlertKind,
    /// The full evaluation window the alert was computed over.
    pub window: WindowStats,
    /// When the alert was triggered.
    pub triggered_at: DateTime<Utc>,
}

/// Sliding-window anomaly detection engine.
///
/// Fed via [`observe`](Self::observe); [`evaluate`](Self::evaluate) computes
/// alerts over the window ending at a supplied instant (pure over stored
/// samples). Internally guarded by a `parking_lot::Mutex`; no lock is held
/// across an `.await` (all methods are synchronous).
pub struct AlertingEngine {
    config: AlertingConfig,
    samples: Mutex<Vec<Sample>>,
}

/// Convert a `u64` seconds value into a [`TimeDelta`], saturating at
/// [`TimeDelta::MAX`] instead of panicking on overflow.
fn secs_delta(secs: u64) -> TimeDelta {
    TimeDelta::try_seconds(i64::try_from(secs).unwrap_or(i64::MAX)).unwrap_or(TimeDelta::MAX)
}

/// Subtract a delta from a timestamp, saturating at [`DateTime::MIN_UTC`].
fn sub_delta(at: DateTime<Utc>, delta: TimeDelta) -> DateTime<Utc> {
    at.checked_sub_signed(delta)
        .unwrap_or(DateTime::<Utc>::MIN_UTC)
}

/// Aggregate samples with `at` in `[start, end]` (inclusive both ends).
fn aggregate_inclusive(samples: &[Sample], start: DateTime<Utc>, end: DateTime<Utc>) -> WindowStats {
    let mut stats = WindowStats {
        requests: 0,
        errors: 0,
        cost_micros: 0,
        window_start: start,
        window_end: end,
    };
    for sample in samples {
        if sample.at >= start && sample.at <= end {
            stats.requests += 1;
            if sample.is_error {
                stats.errors += 1;
            }
            stats.cost_micros = stats.cost_micros.saturating_add(sample.cost_micros);
        }
    }
    stats
}

/// Aggregate samples with `at` in `[start, end)` (end exclusive).
fn aggregate_half_open(samples: &[Sample], start: DateTime<Utc>, end: DateTime<Utc>) -> WindowStats {
    let mut stats = WindowStats {
        requests: 0,
        errors: 0,
        cost_micros: 0,
        window_start: start,
        window_end: end,
    };
    for sample in samples {
        if sample.at >= start && sample.at < end {
            stats.requests += 1;
            if sample.is_error {
                stats.errors += 1;
            }
            stats.cost_micros = stats.cost_micros.saturating_add(sample.cost_micros);
        }
    }
    stats
}

impl AlertingEngine {
    /// Create an engine from alerting configuration.
    pub fn new(config: &AlertingConfig) -> Self {
        Self {
            config: config.clone(),
            samples: Mutex::new(Vec::new()),
        }
    }

    /// Record a request sample.
    ///
    /// Opportunistically prunes samples older than `2 * window_secs` relative
    /// to the incoming sample's timestamp. The lock is never held across an
    /// `.await` (this method is synchronous).
    pub fn observe(&self, sample: Sample) {
        let twice_window = secs_delta(self.config.window_secs.saturating_mul(2));
        let prune_before = sub_delta(sample.at, twice_window);
        let mut samples = self.samples.lock();
        samples.retain(|s| s.at >= prune_before);
        samples.push(sample);
    }

    /// Evaluate anomalies over the window `[now - window_secs, now]`.
    ///
    /// Returns an empty vector when alerting is disabled. Both
    /// [`AlertKind::CostSpike`] and [`AlertKind::ErrorRate`] may fire in a
    /// single evaluation. Pure over stored samples: no mutation, no I/O.
    pub fn evaluate(&self, now: DateTime<Utc>) -> Vec<Alert> {
        if !self.config.enabled {
            return Vec::new();
        }

        let window = secs_delta(self.config.window_secs);
        let window_start = sub_delta(now, window);
        let samples = self.samples.lock();
        let full = aggregate_inclusive(&samples, window_start, now);

        let mut alerts = Vec::new();

        // ── CostSpike: baseline [now-window, now-window/2), current
        //    [now-window/2, now] ────────────────────────────────────────
        let half = secs_delta(self.config.window_secs / 2);
        let mid = now.checked_sub_signed(half).unwrap_or(now);
        let baseline = aggregate_half_open(&samples, window_start, mid);
        let current = aggregate_inclusive(&samples, mid, now);

        // Current-half gate: at least `max(min_requests / 2, 1)` requests
        // (saturating) before a spike may fire.
        let min_current_requests = u64::from(self.config.min_requests / 2).max(1);
        if current.requests >= min_current_requests
            && baseline.cost_micros > 0
            && u128::from(current.cost_micros) * 100
                > u128::from(baseline.cost_micros) * u128::from(self.config.cost_spike_percent)
        {
            // `current.cost_micros > baseline.cost_micros` holds whenever the
            // condition above is true with `cost_spike_percent >= 100`
            // (validated when enabled); saturating_sub guards invalid configs.
            let percent_over = u32::try_from(
                current
                    .cost_micros
                    .saturating_sub(baseline.cost_micros)
                    .saturating_mul(100)
                    / baseline.cost_micros,
            )
            .unwrap_or(u32::MAX);
            alerts.push(Alert {
                kind: AlertKind::CostSpike {
                    baseline_cost_micros: baseline.cost_micros,
                    current_cost_micros: current.cost_micros,
                    percent_over,
                },
                window: full.clone(),
                triggered_at: now,
            });
        }

        // ── ErrorRate: full-window error fraction ──────────────────────
        // `full.requests > 0` guards division; with `min_requests == 0` an
        // empty window has no defined error rate and must not fire.
        let min_requests = u64::from(self.config.min_requests);
        if full.requests > 0
            && full.requests >= min_requests
            && full.errors.saturating_mul(100)
                >= full
                    .requests
                    .saturating_mul(u64::from(self.config.error_rate_percent))
        {
            let percent = u32::try_from(full.errors.saturating_mul(100) / full.requests).unwrap_or(u32::MAX);
            alerts.push(Alert {
                kind: AlertKind::ErrorRate {
                    errors: full.errors,
                    requests: full.requests,
                    percent,
                },
                window: full,
                triggered_at: now,
            });
        }

        alerts
    }

    /// Aggregate the current window (`[now - window_secs, now]` at wall
    /// clock) without evaluating alerts. Intended for tests/inspection.
    pub fn engine_snapshot(&self) -> WindowStats {
        let now = Utc::now();
        let window = secs_delta(self.config.window_secs);
        let window_start = sub_delta(now, window);
        let samples = self.samples.lock();
        aggregate_inclusive(&samples, window_start, now)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn config(enabled: bool, window_secs: u64, min_requests: u32) -> AlertingConfig {
        AlertingConfig {
            enabled,
            cost_spike_percent: 200,
            error_rate_percent: 25,
            window_secs,
            min_requests,
            webhook_url: None,
        }
    }

    /// Sample `offset_secs` in the past relative to "now".
    fn sample(offset_secs: i64, cost_micros: u64, is_error: bool) -> Sample {
        Sample {
            cost_micros,
            is_error,
            at: Utc::now() - Duration::seconds(offset_secs),
        }
    }

    #[test]
    fn window_rollover_samples_age_out() {
        let engine = AlertingEngine::new(&config(true, 100, 1));
        // 200s-old sample is pruned on observe (older than 2*window = 200s);
        // the 10s-old sample remains.
        engine.observe(sample(200, 1_000, false));
        engine.observe(sample(10, 500, false));

        let stats = engine.engine_snapshot();
        assert_eq!(stats.requests, 1, "old sample should be pruned/aged out");
        assert_eq!(stats.cost_micros, 500);
    }

    #[test]
    fn evaluate_excludes_samples_outside_window() {
        let engine = AlertingEngine::new(&config(true, 100, 1));
        engine.observe(sample(150, 1_000, true)); // outside [now-100, now]
        engine.observe(sample(10, 500, false));

        let alerts = engine.evaluate(Utc::now());
        assert!(
            alerts.is_empty(),
            "out-of-window error sample must not trigger: {alerts:?}"
        );
    }

    #[test]
    fn error_rate_boundary_exactly_at_percent_fires() {
        // 2 errors / 4 requests = exactly 50%; threshold 50% → fires.
        let mut cfg = config(true, 300, 4);
        cfg.error_rate_percent = 50;
        let engine = AlertingEngine::new(&cfg);
        engine.observe(sample(30, 100, true));
        engine.observe(sample(20, 100, true));
        engine.observe(sample(10, 100, false));
        engine.observe(sample(5, 100, false));

        let alerts = engine.evaluate(Utc::now());
        assert_eq!(alerts.len(), 1);
        match &alerts[0].kind {
            AlertKind::ErrorRate {
                errors,
                requests,
                percent,
            } => {
                assert_eq!(*errors, 2);
                assert_eq!(*requests, 4);
                assert_eq!(*percent, 50);
            }
            other => panic!("expected ErrorRate, got {other:?}"),
        }
    }

    #[test]
    fn error_rate_below_percent_does_not_fire() {
        // 1 error / 4 requests = 25%; threshold 26% → below, no alert.
        let mut cfg = config(true, 300, 4);
        cfg.error_rate_percent = 26;
        let engine = AlertingEngine::new(&cfg);
        engine.observe(sample(30, 100, true));
        engine.observe(sample(20, 100, false));
        engine.observe(sample(10, 100, false));
        engine.observe(sample(5, 100, false));

        assert!(engine.evaluate(Utc::now()).is_empty());
    }

    #[test]
    fn min_requests_gate_blocks_alert() {
        // 1 error / 2 requests = 50% ≥ 25%, but 2 < min_requests 4.
        let engine = AlertingEngine::new(&config(true, 300, 4));
        engine.observe(sample(30, 100, true));
        engine.observe(sample(10, 100, false));

        assert!(engine.evaluate(Utc::now()).is_empty());
    }

    #[test]
    fn disabled_engine_emits_nothing() {
        let engine = AlertingEngine::new(&config(false, 300, 1));
        engine.observe(sample(30, 100, true));
        engine.observe(sample(10, 100, false));

        assert!(engine.evaluate(Utc::now()).is_empty());
    }

    #[test]
    fn cost_spike_synthetic_halves() {
        // Window 100s, spike threshold 200% (2×).
        // Baseline half [now-100, now-50): two samples totaling 2000 micros.
        // Current half [now-50, now]: two samples totaling 4500 micros
        //   → 4500 * 100 > 2000 * 200 (450000 > 400000) → fires.
        // percent_over = (4500 - 2000) * 100 / 2000 = 125.
        let engine = AlertingEngine::new(&config(true, 100, 1));
        engine.observe(sample(90, 1000, false)); // baseline
        engine.observe(sample(60, 1000, false)); // baseline
        engine.observe(sample(40, 2000, false)); // current
        engine.observe(sample(10, 2500, false)); // current

        let alerts = engine.evaluate(Utc::now());
        let spike = alerts
            .iter()
            .find_map(|a| match &a.kind {
                AlertKind::CostSpike {
                    baseline_cost_micros,
                    current_cost_micros,
                    percent_over,
                } => Some((*baseline_cost_micros, *current_cost_micros, *percent_over)),
                _ => None,
            })
            .expect("expected a CostSpike alert");
        assert_eq!(spike, (2000, 4500, 125));
    }

    #[test]
    fn cost_spike_warmup_no_baseline_no_alert() {
        // Only current-half samples exist; baseline cost is 0 → no spike
        // (warmup).
        let engine = AlertingEngine::new(&config(true, 100, 1));
        engine.observe(sample(40, 5000, false));
        engine.observe(sample(10, 5000, false));

        let alerts = engine.evaluate(Utc::now());
        assert!(
            !alerts
                .iter()
                .any(|a| matches!(a.kind, AlertKind::CostSpike { .. })),
            "warmup must not fire CostSpike: {alerts:?}"
        );
    }

    #[test]
    fn both_alerts_in_one_evaluate() {
        // Baseline half cheap, current half expensive (spike), and the full
        // window has errors over threshold (error rate).
        let engine = AlertingEngine::new(&config(true, 100, 1));
        engine.observe(sample(90, 100, false)); // baseline
        engine.observe(sample(60, 100, false)); // baseline
        engine.observe(sample(40, 3000, true)); // current, error
        engine.observe(sample(10, 3000, false)); // current

        let alerts = engine.evaluate(Utc::now());
        let has_spike = alerts
            .iter()
            .any(|a| matches!(a.kind, AlertKind::CostSpike { .. }));
        let has_error_rate = alerts
            .iter()
            .any(|a| matches!(a.kind, AlertKind::ErrorRate { .. }));
        assert!(has_spike, "expected CostSpike: {alerts:?}");
        assert!(has_error_rate, "expected ErrorRate: {alerts:?}");
    }

    #[test]
    fn absurd_percent_saturates_to_u32_max() {
        // Baseline cost 1 micro; current cost enormous → percent_over overflows
        // u32 and must saturate, not panic.
        let mut cfg = config(true, 100, 1);
        cfg.cost_spike_percent = 150;
        let engine = AlertingEngine::new(&cfg);
        engine.observe(sample(90, 1, false)); // baseline: 1 micro
        engine.observe(sample(40, u64::MAX / 2, false)); // current
        engine.observe(sample(10, u64::MAX / 2, false)); // current

        let alerts = engine.evaluate(Utc::now());
        let spike = alerts
            .iter()
            .find_map(|a| match &a.kind {
                AlertKind::CostSpike { percent_over, .. } => Some(*percent_over),
                _ => None,
            })
            .expect("expected a CostSpike alert");
        assert_eq!(spike, u32::MAX);
    }
}
