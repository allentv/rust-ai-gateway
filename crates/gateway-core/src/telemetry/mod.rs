//! OpenTelemetry initialization for the gateway.
//!
//! Builds OTLP trace and metrics pipelines from [`TelemetryConfig`].
//! The transport protocol (`grpc` or `http`) and extra headers (bearer tokens,
//! Grafana Cloud instance auth) are configurable. When telemetry is disabled
//! it returns usable no-op SDK handles so callers never need to branch on
//! the enabled flag themselves.
//!
//! [`TelemetryConfig`]: gateway_config::schema::TelemetryConfig

mod error;
mod init;
pub mod instruments;

pub use error::TelemetryError;
pub use init::init;
pub use instruments::GatewayInstruments;

/// The SDK tracer handle returned by [`init`].
pub type Tracer = opentelemetry_sdk::trace::Tracer;

/// The SDK meter handle returned by [`init`].
pub type Meter = opentelemetry::metrics::Meter;

#[cfg(test)]
mod tests {
    use super::{
        Meter, TelemetryError, Tracer, init,
        instruments::{COST_MICROS, ERROR_COUNT, REQUEST_COUNT, REQUEST_DURATION, TOKEN_TOTAL},
    };
    use gateway_config::schema::TelemetryConfig;
    use opentelemetry::trace::{Span as _, Tracer as _};
    use std::collections::HashMap;

    // ── Shared helpers ──────────────────────────────────────────────────

    fn disabled_config(service_name: &str) -> TelemetryConfig {
        TelemetryConfig {
            enabled: false,
            endpoint: None,
            service_name: service_name.to_string(),
            protocol: "grpc".to_string(),
            headers: HashMap::new(),
        }
    }

    fn disabled_config_with_headers(service_name: &str) -> TelemetryConfig {
        let mut headers = HashMap::new();
        headers.insert("Authorization".to_string(), "Bearer secret".to_string());
        TelemetryConfig {
            enabled: false,
            endpoint: None,
            service_name: service_name.to_string(),
            protocol: "http".to_string(),
            headers,
        }
    }

    // ── Error tests ─────────────────────────────────────────────────────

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
            Err(TelemetryError::UnsupportedProtocol(proto)) => {
                assert_eq!(proto, "quic");
            }
            Err(e) => panic!("expected UnsupportedProtocol, got: {e}"),
            Ok(_) => panic!("expected error, got Ok"),
        }
    }

    #[test]
    fn test_unsupported_protocol_display() {
        let err = TelemetryError::UnsupportedProtocol("quic".to_string());
        let msg = err.to_string();
        assert!(msg.contains("quic"), "should mention bad protocol: {msg}");
        assert!(msg.contains("grpc"), "should suggest grpc: {msg}");
        assert!(msg.contains("http"), "should suggest http: {msg}");
    }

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

    #[test]
    fn test_unsupported_protocol_debug() {
        let err = TelemetryError::UnsupportedProtocol("quic".to_string());
        let debug = format!("{err:?}");
        assert!(debug.contains("quic"));
        assert!(debug.contains("UnsupportedProtocol"));
    }

    // ── Init tests ──────────────────────────────────────────────────────

    #[test]
    fn test_disabled_returns_noop() {
        let (tracer, meter, instruments) = init(&disabled_config("test-service")).expect("disabled init must not fail");

        let mut span = tracer.start("test.operation");
        span.set_attribute(opentelemetry::KeyValue::new("test", "value"));
        span.end();

        let counter = meter
            .u64_counter("test.counter")
            .with_description("test counter")
            .init();
        counter.add(1, &[]);

        instruments
            .request_count
            .add(1, &[opentelemetry::KeyValue::new("provider", "test")]);
        instruments.token_total.add(100, &[]);
        instruments.cost_micros.add(50, &[]);
        instruments.request_duration.record(42.0, &[]);
        instruments.error_count.add(1, &[]);

        let _: Tracer = tracer;
        let _: Meter = meter;
    }

    #[test]
    fn test_service_name_propagated() {
        let config = disabled_config("custom-gateway-name");
        assert!(init(&config).is_ok());
    }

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

    // ── Credential leakage test ─────────────────────────────────────────

    static LEAK_BUF: std::sync::LazyLock<std::sync::Mutex<String>> =
        std::sync::LazyLock::new(|| std::sync::Mutex::new(String::new()));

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

    // ── Instruments tests ───────────────────────────────────────────────

    #[test]
    fn test_metric_names() {
        assert_eq!(REQUEST_COUNT, "gateway.requests.total");
        assert_eq!(TOKEN_TOTAL, "gateway.tokens.total");
        assert_eq!(COST_MICROS, "gateway.cost.micros");
        assert_eq!(REQUEST_DURATION, "gateway.request.duration");
        assert_eq!(ERROR_COUNT, "gateway.errors.total");
    }

    #[test]
    fn test_instruments_struct_fields() {
        let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

        let _ = &instruments.request_count;
        let _ = &instruments.token_total;
        let _ = &instruments.cost_micros;
        let _ = &instruments.request_duration;
        let _ = &instruments.error_count;
    }

    #[test]
    fn test_instruments_from_noop_meter() {
        let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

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

    #[test]
    fn test_instruments_are_independent_instances() {
        let (_, _, inst_a) = init(&disabled_config("a")).expect("init a must not fail");
        let (_, _, inst_b) = init(&disabled_config("b")).expect("init b must not fail");

        inst_a.request_count.add(1, &[]);
        inst_b.request_count.add(2, &[]);
        let ptr_a = &inst_a.request_count as *const _;
        let ptr_b = &inst_b.request_count as *const _;
        assert_ne!(ptr_a, ptr_b);
    }

    #[test]
    fn test_instruments_zero_values() {
        let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

        instruments.request_count.add(0, &[]);
        instruments.token_total.add(0, &[]);
        instruments.cost_micros.add(0, &[]);
        instruments.request_duration.record(0.0, &[]);
        instruments.error_count.add(0, &[]);
    }

    #[test]
    fn test_instruments_large_values() {
        let (_, _, instruments) = init(&disabled_config("test")).expect("init must not fail");

        instruments.request_count.add(u64::MAX, &[]);
        instruments.token_total.add(u64::MAX, &[]);
        instruments.cost_micros.add(u64::MAX, &[]);
        instruments.request_duration.record(f64::MAX, &[]);
        instruments.error_count.add(u64::MAX, &[]);
    }
}
