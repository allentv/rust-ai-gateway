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
mod tests;
