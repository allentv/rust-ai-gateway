//! Unit tests for the pricing module.

use super::{estimate_cost_micros, model_price, provider_pricing};
use crate::types::TokenUsage;

fn usage(prompt_tokens: u32, completion_tokens: u32) -> TokenUsage {
    TokenUsage {
        prompt_tokens,
        completion_tokens,
        total_tokens: prompt_tokens + completion_tokens,
    }
}

#[test]
fn test_estimate_gpt4o() {
    // gpt-4o: 1000 prompt @ 0.0025 + 1000 completion @ 0.010 per 1k
    // => (0.0025 + 0.010) * 1000 micros = 12500 micros.
    let u = usage(1000, 1000);
    let cost = estimate_cost_micros("gpt-4o", &u);
    assert!((cost as i64 - 12500).abs() <= 1, "cost was {cost}");
}

#[test]
fn test_estimate_unknown_model_uses_default() {
    // Unknown model falls back to default 0.001 prompt / 0.002 completion.
    let u = usage(1000, 1000);
    let cost = estimate_cost_micros("not-a-real-model", &u);
    // 1000 prompt @ 0.001 + 1000 completion @ 0.002 per 1k USD.
    let expected: u64 = (3.0_f64 * 1000.0).round() as u64;
    assert_eq!(cost, expected);
}

#[test]
fn test_estimate_zero_tokens() {
    let u = usage(0, 0);
    assert_eq!(estimate_cost_micros("gpt-4o", &u), 0);
}

#[test]
fn test_model_price_known_unknown() {
    // Known model across providers.
    assert_eq!(model_price("openai", "gpt-4o"), Some((0.0025, 0.010)));
    assert_eq!(
        model_price("anthropic", "claude-3-opus-20240229"),
        Some((0.015, 0.075))
    );
    assert_eq!(
        model_price("google", "gemini-2.0-flash"),
        Some((0.0001, 0.0004))
    );
    // Unknown provider / model.
    assert_eq!(model_price("openai", "nope"), None);
    assert_eq!(model_price("nope", "gpt-4o"), None);
}

#[test]
fn test_pricing_never_zero_for_known_with_tokens() {
    // gemini-1.5-flash is cheap: tiny usage must still clamp to >= 1.
    let u = usage(1, 1);
    let cost = estimate_cost_micros("gemini-1.5-flash", &u);
    assert!(cost >= 1, "cost was {cost}");
}

#[test]
fn test_provider_pricing_returns_entries() {
    for provider in ["openai", "anthropic", "google"] {
        let table = provider_pricing(provider);
        assert!(!table.is_empty(), "{provider} should have entries");
        for (name, prompt, completion) in table {
            assert!(!name.is_empty());
            assert!(*prompt > 0.0);
            assert!(*completion > 0.0);
        }
    }
    assert!(provider_pricing("unknown").is_empty());
}
