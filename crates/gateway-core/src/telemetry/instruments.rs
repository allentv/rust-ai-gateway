//! Pre-built OTel instruments created once at startup.
//!
//! Holding these avoids repeated `meter.u64_counter(…).build()` calls in
//! hot paths. When telemetry is disabled the underlying instruments are
//! no-ops — zero allocation on `record()`.

use super::Meter;

// ── Metric names ───────────────────────────────────────────────────────

/// Total requests handled, per provider and status.
pub const REQUEST_COUNT: &str = "gateway.requests.total";
/// Total tokens consumed, per provider and token type (input/output).
pub const TOKEN_TOTAL: &str = "gateway.tokens.total";
/// Estimated cost in micro-dollars, per provider.
pub const COST_MICROS: &str = "gateway.cost.micros";
/// Request duration in milliseconds, per provider.
pub const REQUEST_DURATION: &str = "gateway.request.duration";
/// Total errors, per provider and error type.
pub const ERROR_COUNT: &str = "gateway.errors.total";
/// Total MCP tool calls, per tool name, server, and status.
pub const MCP_TOOL_CALLS: &str = "gateway.mcp.tool_calls";
/// Total OPA policy evaluations, per decision and fallback status.
pub const OPA_EVALUATIONS: &str = "gateway.opa.evaluations.total";
/// OPA evaluation duration in seconds.
pub const OPA_EVALUATION_DURATION: &str = "gateway.opa.evaluation.duration";
/// Total OPA errors, per error type.
pub const OPA_ERRORS: &str = "gateway.opa.errors.total";
/// Total OPA fallback invocations, per fallback strategy.
pub const OPA_FALLBACKS: &str = "gateway.opa.fallbacks.total";

// ── Instruments ────────────────────────────────────────────────────────

/// Pre-built OTel instruments created once at startup.
///
/// Holding these avoids repeated `meter.u64_counter(…).build()` calls in
/// hot paths.  When telemetry is disabled the underlying instruments are
/// no-ops — zero allocation on `record()`.
pub struct GatewayInstruments {
    /// `gateway.requests.total` — increment after routing resolves the provider.
    pub request_count: opentelemetry::metrics::Counter<u64>,
    /// `gateway.tokens.total` — increment with prompt/completion token counts.
    pub token_total: opentelemetry::metrics::Counter<u64>,
    /// `gateway.cost.micros` — increment with estimated micro-dollar cost.
    pub cost_micros: opentelemetry::metrics::Counter<u64>,
    /// `gateway.request.duration` — record provider call latency in ms.
    pub request_duration: opentelemetry::metrics::Histogram<f64>,
    /// `gateway.errors.total` — increment on provider/auth errors.
    pub error_count: opentelemetry::metrics::Counter<u64>,
    /// `gateway.mcp.tool_calls` — increment on MCP tool invocations.
    pub mcp_tool_calls: opentelemetry::metrics::Counter<u64>,
    /// `gateway.opa.evaluations.total` — increment on OPA policy evaluations.
    pub opa_evaluations: opentelemetry::metrics::Counter<u64>,
    /// `gateway.opa.evaluation.duration` — record OPA evaluation latency.
    pub opa_evaluation_duration: opentelemetry::metrics::Histogram<f64>,
    /// `gateway.opa.errors.total` — increment on OPA errors.
    pub opa_errors: opentelemetry::metrics::Counter<u64>,
    /// `gateway.opa.fallbacks.total` — increment on OPA fallback invocations.
    pub opa_fallbacks: opentelemetry::metrics::Counter<u64>,
}

impl GatewayInstruments {
    /// Build all instruments from the given meter.
    pub(crate) fn from_meter(meter: &Meter) -> Self {
        Self {
            request_count: meter
                .u64_counter(REQUEST_COUNT)
                .with_description("Total requests handled")
                .init(),
            token_total: meter
                .u64_counter(TOKEN_TOTAL)
                .with_description("Total tokens consumed")
                .init(),
            cost_micros: meter
                .u64_counter(COST_MICROS)
                .with_description("Estimated cost in micro-dollars")
                .init(),
            request_duration: meter
                .f64_histogram(REQUEST_DURATION)
                .with_description("Request duration in milliseconds")
                .init(),
            error_count: meter
                .u64_counter(ERROR_COUNT)
                .with_description("Total errors")
                .init(),
            mcp_tool_calls: meter
                .u64_counter(MCP_TOOL_CALLS)
                .with_description("Total MCP tool calls")
                .init(),
            opa_evaluations: meter
                .u64_counter(OPA_EVALUATIONS)
                .with_description("Total OPA policy evaluations")
                .init(),
            opa_evaluation_duration: meter
                .f64_histogram(OPA_EVALUATION_DURATION)
                .with_description("OPA evaluation duration in seconds")
                .init(),
            opa_errors: meter
                .u64_counter(OPA_ERRORS)
                .with_description("Total OPA errors")
                .init(),
            opa_fallbacks: meter
                .u64_counter(OPA_FALLBACKS)
                .with_description("Total OPA fallback invocations")
                .init(),
        }
    }
}
