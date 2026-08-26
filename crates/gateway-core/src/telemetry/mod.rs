//! OpenTelemetry initialization for the gateway.
//!
//! This module builds an OTLP/gRPC trace pipeline and an OTLP/gRPC metrics
//! pipeline from the gateway's [`TelemetryConfig`]. When telemetry is disabled
//! it returns usable no-op SDK handles so callers never need to branch on the
//! enabled flag themselves.
//!
//! [`TelemetryConfig`]: gateway_config::schema::TelemetryConfig

use gateway_config::schema::TelemetryConfig;
use opentelemetry::metrics::MeterProvider as _;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry::KeyValue;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::runtime;
use opentelemetry_sdk::trace::TracerProvider;
use opentelemetry_sdk::{metrics::SdkMeterProvider, Resource};
use opentelemetry_semantic_conventions::resource::SERVICE_NAME;

/// Instrumentation library name attached to every span and metric.
///
/// This is a constant identifier for the gateway's own instrumentation; the
/// *service* name (from `TelemetryConfig.service_name`) is attached as the
/// `service.name` resource attribute instead, which is what identifies the
/// deployed service in a collector and dashboards.
const INSTRUMENTATION_NAME: &str = "gateway-core";

/// The SDK tracer handle returned by [`init`].
pub type Tracer = opentelemetry_sdk::trace::Tracer;

/// The SDK meter handle returned by [`init`].
pub type Meter = opentelemetry::metrics::Meter;

/// Default OTLP endpoint used when `TelemetryConfig.endpoint` is `None`.
const DEFAULT_OTLP_ENDPOINT: &str = "http://localhost:4317";

/// Errors that can occur while initializing telemetry.
#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    /// Building the OTLP trace pipeline (exporter, provider) failed.
    #[error("failed to initialize OTLP trace pipeline: {0}")]
    Trace(#[from] opentelemetry::trace::TraceError),

    /// Building the OTLP metrics pipeline (exporter, provider) failed.
    #[error("failed to initialize OTLP metrics pipeline: {0}")]
    Metrics(#[from] opentelemetry::metrics::MetricsError),
}

/// Initializes OpenTelemetry from the given configuration.
///
/// Returns a connected tracer and meter:
///
/// * When `config.enabled` is `false` — the [default] — returns SDK no-op
///   handles that accept spans/counters without erroring, and never fails.
/// * When `config.enabled` is `true` — builds an OTLP/gRPC exporter against
///   `config.endpoint` (falling back to [`DEFAULT_OTLP_ENDPOINT`]), tags all
///   exported telemetry with `config.service_name` via the `service.name`
///   resource attribute, installs both providers as the process-wide global
///   providers, and returns live handles.
///
/// [default]: TelemetryConfig::enabled
pub fn init(config: &TelemetryConfig) -> Result<(Tracer, Meter), TelemetryError> {
    if !config.enabled {
        return Ok(noop_handles());
    }

    let endpoint = config.endpoint.as_deref().unwrap_or(DEFAULT_OTLP_ENDPOINT);

    let resource = Resource::new(vec![KeyValue::new(
        SERVICE_NAME,
        config.service_name.clone(),
    )]);

    let tracer_provider = opentelemetry_otlp::new_pipeline()
        .tracing()
        .with_exporter(
            opentelemetry_otlp::new_exporter()
                .tonic()
                .with_endpoint(endpoint),
        )
        .with_trace_config(
            opentelemetry_sdk::trace::Config::default().with_resource(resource.clone()),
        )
        .install_batch(runtime::Tokio)?;

    let meter_provider = opentelemetry_otlp::new_pipeline()
        .metrics(runtime::Tokio)
        .with_exporter(
            opentelemetry_otlp::new_exporter()
                .tonic()
                .with_endpoint(endpoint),
        )
        .with_resource(resource)
        .build()?;

    opentelemetry::global::set_tracer_provider(tracer_provider.clone());
    opentelemetry::global::set_meter_provider(meter_provider.clone());

    Ok((
        tracer_provider.tracer(INSTRUMENTATION_NAME),
        meter_provider.meter(INSTRUMENTATION_NAME),
    ))
}

/// Builds provider-free SDK handles for the disabled configuration.
///
/// A tracer from a `TracerProvider` with no span processors and a meter from
/// an `SdkMeterProvider` with no readers accept and silently drop records, so
/// callers can exercise their full code path regardless of the flag.
fn noop_handles() -> (Tracer, Meter) {
    let tracer_provider = TracerProvider::builder().build();
    let meter_provider = SdkMeterProvider::builder().build();
    (
        tracer_provider.tracer(INSTRUMENTATION_NAME),
        meter_provider.meter(INSTRUMENTATION_NAME),
    )
}

#[cfg(test)]
mod tests;
