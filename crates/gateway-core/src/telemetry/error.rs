//! Errors that can occur while initializing telemetry.

/// Errors that can occur while initializing telemetry.
#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    /// Building the OTLP trace pipeline (exporter, provider) failed.
    #[error("failed to initialize OTLP trace pipeline: {0}")]
    Trace(#[from] opentelemetry::trace::TraceError),

    /// Building the OTLP metrics pipeline (exporter, provider) failed.
    #[error("failed to initialize OTLP metrics pipeline: {0}")]
    Metrics(#[from] opentelemetry::metrics::MetricsError),

    /// An unsupported protocol was specified.
    #[error("unsupported telemetry protocol '{0}': expected 'grpc' or 'http'")]
    UnsupportedProtocol(String),
}
