//! Per-provider per-model cost estimation for the gateway cost meter.
//!
//! Prices are stored per provider (openai, anthropic, google) keyed by the
//! exact model name, expressed in USD per 1000 tokens. Unknown providers and
//! models fall back to a default price so rough estimates are always produced.

use crate::types::TokenUsage;

/// Micro-dollars per US dollar (1 USD = 1_000_000 micros).
const MICROS_PER_DOLLAR: u64 = 1_000_000;

/// Default price per 1k tokens (USD) for unknown providers/models.
const DEFAULT_PROMPT_PRICE: f64 = 0.001;
const DEFAULT_COMPLETION_PRICE: f64 = 0.002;

type ModelTable = (&'static str, f64, f64);

/// Per-model prompt/completion prices (USD per 1k tokens) for OpenAI models.
const OPENAI: &[ModelTable] = &[
    ("gpt-4o", 0.0025, 0.010),
    ("gpt-4o-mini", 0.00015, 0.0006),
    ("gpt-4-turbo", 0.010, 0.030),
    ("gpt-4", 0.030, 0.060),
    ("gpt-3.5-turbo", 0.0005, 0.0015),
];

/// Per-model: pricing prices (USD per 1k tokens) for Anthropic models.
const ANTHROPIC: &[ModelTable] = &[
    ("claude-sonnet-4-20250514", 0.003, 0.015),
    ("claude-3-5-sonnet-20241022", 0.003, 0.015),
    ("claude-3-5-haiku-20240307", 0.0008, 0.004),
    ("claude-3-opus-20240229", 0.015, 0.075),
    ("claude-3-sonnet-20240229", 0.003, 0.015),
    ("claude-3-haiku-20240307", 0.00025, 0.00125),
    ("claude-sonnet-4", 0.003, 0.015),
];

/// Per-model: pricing (USD per 1k tokens) for Google (gemini) models.
const GOOGLE: &[ModelTable] = &[
    ("gemini-2.0-flash", 0.0001, 0.0004),
    ("gemini-2.0-pro", 0.00125, 0.005),
    ("gemini-1.5-flash", 0.000075, 0.0003),
    ("gemini-1.5-pro", 0.00125, 0.005),
];

/// Returns the per-model pricing table for the given provider.
///
/// Each entry is `(model_name, prompt_price_per_1k, completion_price_per_1k)`
/// with prices expressed in USD per 1000 tokens. Unknown providers yield an
/// empty slice; callers fall back to default pricing.
pub fn provider_pricing(provider: &str) -> &'static [(&'static str, f64, f64)] {
    match provider {
        "openai" => OPENAI,
        "anthropic" => ANTHROPIC,
        "google" => GOOGLE,
        _ => &[],
    }
}

/// Looks up the price per 1k tokens (prompt, completion) in USD for a model.
///
/// Returns `None` when the provider is unknown or the model is not listed.
pub fn model_price(provider: &str, model: &str) -> Option<(f64, f64)> {
    provider_pricing(provider)
        .iter()
        .find(|(name, _, _)| *name == model)
        .map(|(_, prompt, completion)| (*prompt, *completion))
}

/// Estimates the cost of a request in micro-dollars (1 USD = 1_000_000 micros).
///
/// The estimate is `(prompt_tokens * prompt_price_per_1k + completion_tokens *
/// completion_price_per_1k) * 1000.0` using per-1k USD prices, then rounded. A
/// known model with any tokens always estimates to at least 1 micro (never 0);
/// unknown providers and models still estimate with the default price.
pub fn estimate_cost_micros(model: &str, usage: &TokenUsage) -> u64 {
    let (prompt_price, completion_price) = model_price("openai", model)
        .or_else(|| model_price("anthropic", model))
        .or_else(|| model_price("google", model))
        .unwrap_or((DEFAULT_PROMPT_PRICE, DEFAULT_COMPLETION_PRICE));

    let total_usd =
        usage.prompt_tokens as f64 * prompt_price * 0.001 + usage.completion_tokens as f64 * completion_price * 0.001;

    let micros = (total_usd * MICROS_PER_DOLLAR as f64).round() as u64;

    // Never report a zero cost when tokens were actually used. Keyed on the
    // billed counts, not `total_tokens`: a provider can omit or disagree on
    // the total (the Vertex mapping defaults a missing `total_token_count`
    // to 0) while still reporting prompt/completion tokens.
    if micros == 0 && (usage.prompt_tokens > 0 || usage.completion_tokens > 0) {
        1
    } else {
        micros
    }
}

#[cfg(test)]
mod tests {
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
}
