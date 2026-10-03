use serde::{Deserialize, Serialize};

/// Virtual key configuration — per-team/project virtual keys with budgets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VirtualKeyConfig {
    /// Enable virtual keys (default: false).
    #[serde(default)]
    pub enabled: bool,
    /// Budget limits applied to virtual keys without an explicit budget.
    #[serde(default)]
    pub default_budget: Option<BudgetLimits>,
    /// Default token-per-minute rate limit for virtual keys.
    pub default_tokens_per_minute: Option<u32>,
}

/// Budget limits for a virtual key.
///
/// All limits are optional; unset limits are unenforced. Exceeding an
/// enforced budget returns `429 Too Many Requests`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BudgetLimits {
    /// Maximum cumulative cost in micros (1 USD = 1_000_000 micros).
    pub max_cost_micros: Option<u64>,
    /// Maximum total tokens.
    pub max_tokens: Option<u32>,
    /// Maximum total requests.
    pub max_requests: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── VirtualKeyConfig ───────────────────────────────────────────

    #[test]
    fn virtual_key_config_defaults() {
        let cfg = VirtualKeyConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.default_budget.is_none());
        assert!(cfg.default_tokens_per_minute.is_none());
    }

    #[test]
    fn virtual_key_config_partial_json_uses_defaults() {
        let json = r#"{"enabled": true}"#;
        let cfg: VirtualKeyConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.enabled);
        assert!(cfg.default_budget.is_none());
        assert!(cfg.default_tokens_per_minute.is_none());
    }

    #[test]
    fn virtual_key_config_serde_roundtrip() {
        let cfg = VirtualKeyConfig {
            enabled: true,
            default_budget: Some(BudgetLimits {
                max_cost_micros: Some(50_000_000),
                max_tokens: Some(1_000_000),
                max_requests: Some(10_000),
            }),
            default_tokens_per_minute: Some(600),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: VirtualKeyConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.enabled);
        assert_eq!(decoded.default_tokens_per_minute, Some(600));
        let budget = decoded.default_budget.unwrap();
        assert_eq!(budget.max_cost_micros, Some(50_000_000));
        assert_eq!(budget.max_tokens, Some(1_000_000));
        assert_eq!(budget.max_requests, Some(10_000));
    }

    // ── BudgetLimits ───────────────────────────────────────────────

    #[test]
    fn budget_limits_defaults_are_all_none() {
        let cfg = BudgetLimits::default();
        assert!(cfg.max_cost_micros.is_none());
        assert!(cfg.max_tokens.is_none());
        assert!(cfg.max_requests.is_none());
    }

    #[test]
    fn budget_limits_partial_json_uses_defaults() {
        let json = r#"{"max_tokens": 500}"#;
        let cfg: BudgetLimits = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.max_tokens, Some(500));
        assert!(cfg.max_cost_micros.is_none());
        assert!(cfg.max_requests.is_none());
    }

    #[test]
    fn budget_limits_serde_roundtrip() {
        let cfg = BudgetLimits {
            max_cost_micros: Some(1_000_000),
            max_tokens: Some(500_000),
            max_requests: Some(1_000),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: BudgetLimits = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.max_cost_micros, Some(1_000_000));
        assert_eq!(decoded.max_tokens, Some(500_000));
        assert_eq!(decoded.max_requests, Some(1_000));
    }
}
