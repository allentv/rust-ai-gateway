//! Tests for [`GatewayInstruments`] and metric name constants.

use super::super::init;
use super::super::instruments::{COST_MICROS, ERROR_COUNT, REQUEST_COUNT, REQUEST_DURATION, TOKEN_TOTAL};
use super::helpers::disabled_config;

/// Metric names match the expected OTLP convention.
#[test]
fn test_metric_names() {
    assert_eq!(REQUEST_COUNT, "gateway.requests.total");
    assert_eq!(TOKEN_TOTAL, "gateway.tokens.total");
    assert_eq!(COST_MICROS, "gateway.cost.micros");
    assert_eq!(REQUEST_DURATION, "gateway.request.duration");
    assert_eq!(ERROR_COUNT, "gateway.errors.total");
}

/// All instrument fields are public and accessible (compile-time check).
#[test]
fn test_instruments_struct_fields() {
    let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

    let _ = &instruments.request_count;
    let _ = &instruments.token_total;
    let _ = &instruments.cost_micros;
    let _ = &instruments.request_duration;
    let _ = &instruments.error_count;
}

/// Instruments from a no-op meter record without panicking.
#[test]
fn test_instruments_from_noop_meter() {
    let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

    // Simulate typical middleware recording patterns.
    instruments.request_count.add(
        1,
        &[
            opentelemetry::KeyValue::new("provider", "openai"),
            opentelemetry::KeyValue::new("status", "ok"),
        ],
    );
    instruments.token_total.add(
        500,
        &[
            opentelemetry::KeyValue::new("provider", "anthropic"),
            opentelemetry::KeyValue::new("token_type", "input"),
        ],
    );
    instruments.token_total.add(
        200,
        &[
            opentelemetry::KeyValue::new("provider", "anthropic"),
            opentelemetry::KeyValue::new("token_type", "output"),
        ],
    );
    instruments
        .cost_micros
        .add(750, &[opentelemetry::KeyValue::new("provider", "openai")]);
    instruments.request_duration.record(
        123.45,
        &[opentelemetry::KeyValue::new("provider", "openai")],
    );
    instruments.error_count.add(
        1,
        &[
            opentelemetry::KeyValue::new("provider", "openai"),
            opentelemetry::KeyValue::new("error_type", "provider_error"),
        ],
    );
}

/// Each init call produces independent instrument instances.
#[test]
fn test_instruments_are_independent_instances() {
    let (_, _, inst_a) = init(&disabled_config("a")).expect("init a must not fail");
    let (_, _, inst_b) = init(&disabled_config("b")).expect("init b must not fail");

    // Recording on one doesn't affect the other (they're no-ops, but
    // this verifies they're separate allocations).
    inst_a.request_count.add(1, &[]);
    inst_b.request_count.add(2, &[]);
    // If they were the same object, this would be UB; here it just
    // confirms distinct memory addresses.
    let ptr_a = &inst_a.request_count as *const _;
    let ptr_b = &inst_b.request_count as *const _;
    assert_ne!(ptr_a, ptr_b);
}

/// Instruments can record zero-valued measurements.
#[test]
fn test_instruments_zero_values() {
    let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

    instruments.request_count.add(0, &[]);
    instruments.token_total.add(0, &[]);
    instruments.cost_micros.add(0, &[]);
    instruments.request_duration.record(0.0, &[]);
    instruments.error_count.add(0, &[]);
}

/// Instruments can record large values without overflow panics.
#[test]
fn test_instruments_large_values() {
    let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

    instruments.request_count.add(u64::MAX, &[]);
    instruments.token_total.add(u64::MAX, &[]);
    instruments.cost_micros.add(u64::MAX, &[]);
    instruments.request_duration.record(f64::MAX, &[]);
    instruments.error_count.add(u64::MAX, &[]);
}
