//! OpenTelemetry pipeline initialization.
//!
//! Builds OTLP trace and metrics pipelines from [`TelemetryConfig`].
//! When telemetry is disabled, returns no-op SDK handles.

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

use super::instruments::GatewayInstruments;
use super::{Meter, TelemetryError, Tracer};

/// Instrumentation library name attached to every span and metric.
const INSTRUMENTATION_NAME: &str = "gateway-core";

/// Default OTLP endpoint used when `TelemetryConfig.endpoint` is `None`.
const DEFAULT_OTLP_ENDPOINT: &str = "http://localhost:4317";

/// Initializes OpenTelemetry from the given configuration.
///
/// * When `config.enabled` is `false` — returns SDK no-op handles.
/// * When `config.enabled` is `true` — builds an OTLP exporter against
///   `config.endpoint` using `config.protocol` (`grpc` or `http`),
///   applies `config.headers`, and installs both providers globally.
pub fn init(config: &TelemetryConfig) -> Result<(Tracer, Meter, GatewayInstruments), TelemetryError> {
    if !config.enabled {
        return Ok(noop_handles());
    }

    let endpoint = config.endpoint.as_deref().unwrap_or(DEFAULT_OTLP_ENDPOINT);
    let resource = Resource::new(vec![KeyValue::new(
        SERVICE_NAME,
        config.service_name.clone(),
    )]);

    match config.protocol.as_str() {
        "grpc" => build_pipelines_grpc(endpoint, &config.headers, resource),
        "http" => build_pipelines_http(endpoint, &config.headers, resource),
        other => Err(TelemetryError::UnsupportedProtocol(other.to_string())),
    }
}

/// Build gRPC (tonic) exporter pipelines.
fn build_pipelines_grpc(
    endpoint: &str,
    headers: &HashMap<String, String>,
    resource: Resource,
) -> Result<(Tracer, Meter, GatewayInstruments), TelemetryError> {
    let tonic_metadata = headers_to_metadata(headers);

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

    install_providers(tracer_provider, meter_provider)
}

/// Build HTTP exporter pipelines.
fn build_pipelines_http(
    endpoint: &str,
    headers: &HashMap<String, String>,
    resource: Resource,
) -> Result<(Tracer, Meter, GatewayInstruments), TelemetryError> {
    let make_exporter = || {
        let mut exporter = opentelemetry_otlp::new_exporter()
            .http()
            .with_endpoint(endpoint);
        if !headers.is_empty() {
            exporter = exporter.with_headers(headers.clone());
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

    install_providers(tracer_provider, meter_provider)
}

/// Install providers globally and return handles.
fn install_providers(
    tracer_provider: TracerProvider,
    meter_provider: SdkMeterProvider,
) -> Result<(Tracer, Meter, GatewayInstruments), TelemetryError> {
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

/// Returns no-op SDK handles for disabled telemetry.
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

/// Convert a header map to a tonic `MetadataMap` for gRPC export.
///
/// Invalid keys or values are silently skipped.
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
