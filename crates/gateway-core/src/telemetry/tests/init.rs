//! Tests for [`init`] and the OTLP pipeline setup.

use std::collections::HashMap;

use gateway_config::schema::TelemetryConfig;
use opentelemetry::trace::{Span as _, Tracer as _};

use super::super::init;
use super::helpers::{disabled_config, disabled_config_with_headers};

// ── Disabled-path tests ────────────────────────────────────────────────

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
    let _: super::super::Tracer = tracer;
    let _: super::super::Meter = meter;
}

/// Disabled init with a custom service name succeeds.
#[test]
fn test_service_name_propagated() {
    let config = disabled_config("custom-gateway-name");
    assert!(init(&config).is_ok());
}

/// Disabled telemetry still returns no-op handles regardless of protocol/headers.
#[test]
fn test_disabled_returns_noop_with_protocol_and_headers() {
    let (tracer, meter, instruments) =
        init(&disabled_config_with_headers("test")).expect("disabled init must not fail");

    let mut span = tracer.start("test.op");
    span.end();
    let counter = meter.u64_counter("test.counter").init();
    counter.add(1, &[]);
    instruments.request_count.add(1, &[]);
}

// ── Credential leakage test ────────────────────────────────────────────

/// Shared buffer for the credential-leakage test and its LogWriter.
static LEAK_BUF: std::sync::LazyLock<std::sync::Mutex<String>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(String::new()));

/// Telemetry init must never log header values (credential leakage).
#[test]
fn test_init_does_not_leak_header_values() {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    LEAK_BUF.lock().unwrap().clear();

    let secret_value = "Bearer s3cr3t-t0k3n-12345";

    let config = TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: "test".to_string(),
        protocol: "grpc".to_string(),
        headers: {
            let mut h = HashMap::new();
            h.insert("Authorization".to_string(), secret_value.to_string());
            h.insert("X-Custom-Header".to_string(), "custom-value".to_string());
            h
        },
    };

    let layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_writer(|| LogWriter);

    let subscriber = tracing_subscriber::registry().with(layer);
    let _guard = subscriber.set_default();

    let _ = init(&config);

    drop(_guard);
    let output = LEAK_BUF.lock().unwrap();

    assert!(
        !output.contains(secret_value),
        "header value leaked into logs: {output}"
    );
    assert!(
        !output.contains("s3cr3t-t0k3n"),
        "partial header value leaked into logs: {output}"
    );
    assert!(
        !output.contains("custom-value"),
        "custom header value leaked into logs: {output}"
    );
}

/// A `tracing` writer that appends to the module-level `LEAK_BUF`.
struct LogWriter;

impl std::io::Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut s) = LEAK_BUF.lock() {
            s.push_str(&String::from_utf8_lossy(buf));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
