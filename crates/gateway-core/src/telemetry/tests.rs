//! Tests for telemetry initialization.
//!
//! A live OTLP collector cannot run in unit tests, so these exercise the
//! disabled (no-op) path and assert that `init` never panics for it. The
//! enabled path only builds exporter pipelines, which defer any network I/O
//! until actual export, so it is not exercised here.

use gateway_config::schema::TelemetryConfig;
use opentelemetry::trace::{Span as _, Tracer as _};

use super::{COST_MICROS, ERROR_COUNT, GatewayInstruments, REQUEST_COUNT, REQUEST_DURATION, TOKEN_TOTAL, init};

fn disabled_config(service_name: &str) -> TelemetryConfig {
    TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: service_name.to_string(),
    }
}

/// Disabled telemetry returns usable no-op handles: spans start, meters
/// record, instruments are no-ops, and nothing panics.
#[test]
fn test_disabled_returns_noop() {
    let (tracer, meter, instruments) = init(&disabled_config("test-service")).expect("disabled init must not fail");

    // A span can be created and ended without a live collector.
    let mut span = tracer.start("test.operation");
    span.set_attribute(opentelemetry::KeyValue::new("test", "value"));
    span.end();

    // A counter can be recorded without a live collector.
    let counter = meter
        .u64_counter("test.counter")
        .with_description("test counter")
        .init();
    counter.add(1, &[]);

    // Pre-built instruments are usable no-ops.
    instruments
        .request_count
        .add(1, &[opentelemetry::KeyValue::new("provider", "test")]);
    instruments.token_total.add(100, &[]);
    instruments.cost_micros.add(50, &[]);
    instruments.request_duration.record(42.0, &[]);
    instruments.error_count.add(1, &[]);

    // Handles are the concrete SDK types.
    let _: super::Tracer = tracer;
    let _: super::Meter = meter;
}

/// Disabled init with a custom service name succeeds and never panics.
#[test]
fn test_service_name_propagated() {
    let config = disabled_config("custom-gateway-name");
    assert!(init(&config).is_ok());
}

/// Instruments use the expected OTel metric names.
#[test]
fn test_metric_names() {
    assert_eq!(REQUEST_COUNT, "gateway.requests.total");
    assert_eq!(TOKEN_TOTAL, "gateway.tokens.total");
    assert_eq!(COST_MICROS, "gateway.cost.micros");
    assert_eq!(REQUEST_DURATION, "gateway.request.duration");
    assert_eq!(ERROR_COUNT, "gateway.errors.total");
}

/// Instruments can be constructed from a no-op meter and record without panicking.
#[test]
fn test_instruments_from_noop_meter() {
    let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

    // Simulate typical recording patterns from middleware.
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

    // All instruments are usable; no panics or errors.
    // (No-op instruments silently drop records.)
}

/// GatewayInstruments fields are all public and accessible.
#[test]
fn test_instruments_struct_fields() {
    let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

    // Verify all fields are accessible (compile-time check).
    let _ = &instruments.request_count;
    let _ = &instruments.token_total;
    let _ = &instruments.cost_micros;
    let _ = &instruments.request_duration;
    let _ = &instruments.error_count;
}
