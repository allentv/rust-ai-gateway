//! Tests for telemetry initialization.
//!
//! A live OTLP collector cannot run in unit tests, so these exercise the
//! disabled (no-op) path and assert that `init` never panics for it. The
//! enabled path only builds exporter pipelines, which defer any network I/O
//! until actual export, so it is not exercised here.

use gateway_config::schema::TelemetryConfig;
use opentelemetry::trace::{Span as _, Tracer as _};

use std::collections::HashMap;

use super::init;
use super::instruments::{COST_MICROS, ERROR_COUNT, REQUEST_COUNT, REQUEST_DURATION, TOKEN_TOTAL};

fn disabled_config(service_name: &str) -> TelemetryConfig {
    TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: service_name.to_string(),
        protocol: "grpc".to_string(),
        headers: HashMap::new(),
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

/// Unknown protocol returns UnsupportedProtocol error.
#[test]
fn test_unsupported_protocol_error() {
    let config = TelemetryConfig {
        enabled: true,
        endpoint: Some("http://localhost:4317".to_string()),
        service_name: "test".to_string(),
        protocol: "quic".to_string(),
        headers: HashMap::new(),
    };
    match init(&config) {
        Err(super::TelemetryError::UnsupportedProtocol(proto)) => {
            assert_eq!(proto, "quic");
        }
        Err(e) => panic!("expected UnsupportedProtocol, got: {e}"),
        Ok(_) => panic!("expected error, got Ok"),
    }
}

/// Disabled telemetry still returns no-op handles regardless of protocol/headers.
#[test]
fn test_disabled_returns_noop_with_protocol_and_headers() {
    let config = TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: "test".to_string(),
        protocol: "http".to_string(),
        headers: {
            let mut h = HashMap::new();
            h.insert("Authorization".to_string(), "Bearer secret".to_string());
            h
        },
    };
    let (tracer, meter, instruments) = init(&config).expect("disabled init must not fail");

    // No-op handles work.
    let mut span = tracer.start("test.op");
    span.end();
    let counter = meter.u64_counter("test.counter").init();
    counter.add(1, &[]);
    instruments.request_count.add(1, &[]);
}

// Shared buffer for the credential-leakage test and its LogWriter.
static LEAK_BUF: std::sync::LazyLock<std::sync::Mutex<String>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(String::new()));

/// Telemetry init must never log header values (credential leakage).
///
/// Captures tracing output during a disabled init (which still exercises the
/// config path) and asserts that no header value appears in any log line.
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

    // Init exercises the config path; even disabled, it must not log secrets.
    let _ = init(&config);

    // Flush and check captured output.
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
