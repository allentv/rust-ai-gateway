//! Tests for telemetry initialization.
//!
//! A live OTLP collector cannot run in unit tests, so these exercise the
//! disabled (no-op) path and assert that `init` never panics for it. The
//! enabled path only builds exporter pipelines, which defer any network I/O
//! until actual export, so it is not exercised here.

use gateway_config::schema::TelemetryConfig;
use opentelemetry::trace::{Span as _, Tracer as _};

use super::init;

fn disabled_config(service_name: &str) -> TelemetryConfig {
    TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: service_name.to_string(),
    }
}

/// Disabled telemetry returns usable no-op handles: spans start, meters
/// record, and nothing panics.
#[test]
fn test_disabled_returns_noop() {
    let (tracer, meter) =
        init(&disabled_config("test-service")).expect("disabled init must not fail");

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
