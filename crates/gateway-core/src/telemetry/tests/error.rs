//! Tests for [`TelemetryError`].

use super::super::{TelemetryError, init};
use super::helpers::disabled_config;

/// Unknown protocol returns `UnsupportedProtocol` with the bad value.
#[test]
fn test_unsupported_protocol_error() {
    let config = gateway_config::schema::TelemetryConfig {
        enabled: true,
        endpoint: Some("http://localhost:4317".to_string()),
        service_name: "test".to_string(),
        protocol: "quic".to_string(),
        headers: std::collections::HashMap::new(),
    };
    match init(&config) {
        Err(TelemetryError::UnsupportedProtocol(proto)) => {
            assert_eq!(proto, "quic");
        }
        Err(e) => panic!("expected UnsupportedProtocol, got: {e}"),
        Ok(_) => panic!("expected error, got Ok"),
    }
}

/// `UnsupportedProtocol` Display includes the bad protocol name.
#[test]
fn test_unsupported_protocol_display() {
    let err = TelemetryError::UnsupportedProtocol("quic".to_string());
    let msg = err.to_string();
    assert!(msg.contains("quic"), "should mention bad protocol: {msg}");
    assert!(msg.contains("grpc"), "should suggest grpc: {msg}");
    assert!(msg.contains("http"), "should suggest http: {msg}");
}

/// `Trace` variant wraps OTLP trace errors.
#[test]
fn test_trace_error_display() {
    let inner: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::new(
        std::io::ErrorKind::Other,
        "test trace error",
    ));
    let err = TelemetryError::Trace(opentelemetry::trace::TraceError::Other(inner));
    let msg = err.to_string();
    assert!(
        msg.contains("OTLP trace pipeline"),
        "should mention trace pipeline: {msg}"
    );
}

/// `Metrics` variant wraps OTLP metrics errors.
#[test]
fn test_metrics_error_display() {
    let err = TelemetryError::Metrics(opentelemetry::metrics::MetricsError::Other(
        "test metrics error".to_string(),
    ));
    let msg = err.to_string();
    assert!(
        msg.contains("OTLP metrics pipeline"),
        "should mention metrics pipeline: {msg}"
    );
}

/// `UnsupportedProtocol` debug output contains the protocol name.
#[test]
fn test_unsupported_protocol_debug() {
    let err = TelemetryError::UnsupportedProtocol("quic".to_string());
    let debug = format!("{err:?}");
    assert!(debug.contains("quic"));
    assert!(debug.contains("UnsupportedProtocol"));
}
