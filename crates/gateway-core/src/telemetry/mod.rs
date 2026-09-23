//! OpenTelemetry initialization for the gateway.
//!
//! This module builds OTLP trace and metrics pipelines from the gateway's
//! [`TelemetryConfig`]. The transport protocol (`grpc` or `http`) and extra
//! headers (bearer tokens, Grafana Cloud instance auth) are configurable.
//! When telemetry is disabled it returns usable no-op SDK handles so callers
//! never need to branch on the enabled flag themselves.
//!
//! [`TelemetryConfig`]: gateway_config::schema::TelemetryConfig

use std::collections::HashMap;

use gateway_config::schema::TelemetryConfig;
use opentelemetry::KeyValue;
use opentelemetry::metrics::MeterProvider as _;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::runtime;
use opentelemetry_sdk::trace::TracerProvider;
use opentelemetry_sdk::{Resource, metrics::SdkMeterProvider};
use opentelemetry_semantic_conventions::resource::SERVICE_NAME;
use tonic::metadata::{MetadataMap, MetadataValue};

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

// ── Metric names ───────────────────────────────────────────────────────

/// Total requests handled, per provider and status.
pub const REQUEST_COUNT: &str = "gateway.requests.total";
/// Total tokens consumed, per provider and token type (input/output).
pub const TOKEN_TOTAL: &str = "gateway.tokens.total";
/// Estimated cost in micro-dollars, per provider.
pub const COST_MICROS: &str = "gateway.cost.micros";
/// Request duration in milliseconds, per provider.
pub const REQUEST_DURATION: &str = "gateway.request.duration";
/// Total errors, per provider and error type.
pub const ERROR_COUNT: &str = "gateway.errors.total";

// ── Instruments ────────────────────────────────────────────────────────

/// Pre-built OTel instruments created once at startup.
///
/// Holding these avoids repeated `meter.u64_counter(…).build()` calls in
/// hot paths.  When telemetry is disabled the underlying instruments are
/// no-ops — zero allocation on `record()`.
pub struct GatewayInstruments {
    /// `gateway.requests.total` — increment after routing resolves the provider.
    pub request_count: opentelemetry::metrics::Counter<u64>,
    /// `gateway.tokens.total` — increment with prompt/completion token counts.
    pub token_total: opentelemetry::metrics::Counter<u64>,
    /// `gateway.cost.micros` — increment with estimated micro-dollar cost.
    pub cost_micros: opentelemetry::metrics::Counter<u64>,
    /// `gateway.request.duration` — record provider call latency in ms.
    pub request_duration: opentelemetry::metrics::Histogram<f64>,
    /// `gateway.errors.total` — increment on provider/auth errors.
    pub error_count: opentelemetry::metrics::Counter<u64>,
}

impl GatewayInstruments {
    /// Build all instruments from the given meter.
    fn from_meter(meter: &Meter) -> Self {
        Self {
            request_count: meter
                .u64_counter(REQUEST_COUNT)
                .with_description("Total requests handled")
                .init(),
            token_total: meter
                .u64_counter(TOKEN_TOTAL)
                .with_description("Total tokens consumed")
                .init(),
            cost_micros: meter
                .u64_counter(COST_MICROS)
                .with_description("Estimated cost in micro-dollars")
                .init(),
            request_duration: meter
                .f64_histogram(REQUEST_DURATION)
                .with_description("Request duration in milliseconds")
                .init(),
            error_count: meter
                .u64_counter(ERROR_COUNT)
                .with_description("Total errors")
                .init(),
        }
    }
}

/// Default OTLP endpoint used when `TelemetryConfig.endpoint` is `None`.
const DEFAULT_OTLP_ENDPOINT: &str = "http://localhost:4317";

/// Convert a header map to a tonic `MetadataMap` for gRPC export.
///
/// Values that fail to parse as valid metadata are silently skipped — an
/// invalid header value is a configuration error that the collector will
/// surface, not something that should crash the gateway.
fn headers_to_metadata(headers: &HashMap<String, String>) -> MetadataMap {
    let mut map = MetadataMap::with_capacity(headers.len());
    for (key, value) in headers {
        let metadata_key = match tonic::metadata::MetadataKey::from_bytes(key.as_bytes()) {
            Ok(k) => k,
            Err(_) => continue,
        };
        if let Ok(val) = MetadataValue::try_from(value.as_str()) {
            map.insert(metadata_key, val);
        }
    }
    map
}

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

/// Initializes OpenTelemetry from the given configuration.
///
/// Returns a connected tracer, meter, and pre-built instruments:
///
/// * When `config.enabled` is `false` — the [default] — returns SDK no-op
///   handles that accept spans/counters without erroring, and never fails.
/// * When `config.enabled` is `true` — builds an OTLP exporter against
///   `config.endpoint` (falling back to [`DEFAULT_OTLP_ENDPOINT`]) using
///   the protocol specified in `config.protocol` (`grpc` or `http`), applies
///   `config.headers` to every export request, tags all exported telemetry
///   with `config.service_name` via the `service.name` resource attribute,
///   installs both providers as the process-wide global providers, and
///   returns live handles.
///
/// [default]: TelemetryConfig::enabled
pub fn init(config: &TelemetryConfig) -> Result<(Tracer, Meter, GatewayInstruments), TelemetryError> {
    if !config.enabled {
        return Ok(noop_handles());
    }

    let endpoint = config.endpoint.as_deref().unwrap_or(DEFAULT_OTLP_ENDPOINT);

    let resource = Resource::new(vec![KeyValue::new(
        SERVICE_NAME,
        config.service_name.clone(),
    )]);

    // Build the exporter pipeline based on protocol selection.
    // tonic (gRPC) uses with_metadata(MetadataMap); HTTP uses with_headers(HashMap).
    match config.protocol.as_str() {
        "grpc" => {
            let tonic_metadata = headers_to_metadata(&config.headers);

            let make_exporter = || {
                let mut exporter = opentelemetry_otlp::new_exporter()
                    .tonic()
                    .with_endpoint(endpoint);
                if !tonic_metadata.is_empty() {
                    exporter = exporter.with_metadata(tonic_metadata.clone());
                }
                exporter
            };

            let tracer_provider = opentelemetry_otlp::new_pipeline()
                .tracing()
                .with_exporter(make_exporter())
                .with_trace_config(opentelemetry_sdk::trace::Config::default().with_resource(resource.clone()))
                .install_batch(runtime::Tokio)?;

            let meter_provider = opentelemetry_otlp::new_pipeline()
                .metrics(runtime::Tokio)
                .with_exporter(make_exporter())
                .with_resource(resource)
                .build()?;

            opentelemetry::global::set_tracer_provider(tracer_provider.clone());
            opentelemetry::global::set_meter_provider(meter_provider.clone());

            let meter = meter_provider.meter(INSTRUMENTATION_NAME);
            let instruments = GatewayInstruments::from_meter(&meter);

            Ok((
                tracer_provider.tracer(INSTRUMENTATION_NAME),
                meter,
                instruments,
            ))
        }
        "http" => {
            let make_exporter = || {
                let mut exporter = opentelemetry_otlp::new_exporter()
                    .http()
                    .with_endpoint(endpoint);
                if !config.headers.is_empty() {
                    exporter = exporter.with_headers(config.headers.clone());
                }
                exporter
            };

            let tracer_provider = opentelemetry_otlp::new_pipeline()
                .tracing()
                .with_exporter(make_exporter())
                .with_trace_config(opentelemetry_sdk::trace::Config::default().with_resource(resource.clone()))
                .install_batch(runtime::Tokio)?;

            let meter_provider = opentelemetry_otlp::new_pipeline()
                .metrics(runtime::Tokio)
                .with_exporter(make_exporter())
                .with_resource(resource)
                .build()?;

            opentelemetry::global::set_tracer_provider(tracer_provider.clone());
            opentelemetry::global::set_meter_provider(meter_provider.clone());

            let meter = meter_provider.meter(INSTRUMENTATION_NAME);
            let instruments = GatewayInstruments::from_meter(&meter);

            Ok((
                tracer_provider.tracer(INSTRUMENTATION_NAME),
                meter,
                instruments,
            ))
        }
        other => Err(TelemetryError::UnsupportedProtocol(other.to_string())),
    }
}

/// Builds provider-free SDK handles for the disabled configuration.
///
/// A tracer from a `TracerProvider` with no span processors and a meter from
/// an `SdkMeterProvider` with no readers accept and silently drop records, so
/// callers can exercise their full code path regardless of the flag.
fn noop_handles() -> (Tracer, Meter, GatewayInstruments) {
    let tracer_provider = TracerProvider::builder().build();
    let meter_provider = SdkMeterProvider::builder().build();
    let meter = meter_provider.meter(INSTRUMENTATION_NAME);
    let instruments = GatewayInstruments::from_meter(&meter);
    (
        tracer_provider.tracer(INSTRUMENTATION_NAME),
        meter,
        instruments,
    )
}

#[cfg(test)]
mod tests;
