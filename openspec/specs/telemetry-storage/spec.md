# Telemetry Storage with RustFS

## Purpose
Implement a pluggable storage backend for observability data (metrics, traces, logs) using RustFS for S3-compatible interoperability across cloud providers, enabling cost-effective, multi-cloud telemetry storage.

## Requirements

### Requirement: Telemetry storage configuration
- Configuration MUST support `enabled`, `endpoint`, and `service_name`.
- Configuration MUST support `protocol` with values `grpc` (default) and `http`.
- Configuration MUST support `headers` for endpoint authentication (e.g. bearer tokens, Grafana Cloud instance authentication), with `${ENV_VAR}` substitution for sensitive values.

#### Scenario: Telemetry storage config
- **WHEN** telemetry export is enabled with `endpoint`, `protocol`, and `headers`
- **THEN** the gateway initializes the trace and metrics exporters with those settings

#### Scenario: Telemetry storage disabled
- **WHEN** telemetry is disabled
- **THEN** nothing is exported and no-op SDK handles are used

#### Scenario: HTTP protocol with bearer token
- **WHEN** config specifies `protocol: "http"` and `headers.Authorization: "Bearer ${TELEMETRY_TOKEN}"`
- **THEN** the gateway exports over OTLP/HTTP and resolves the token from the environment

#### Scenario: Default protocol
- **WHEN** config specifies no `protocol`
- **THEN** the gateway exports over OTLP/gRPC

### Requirement: OTLP exporter integration
- The gateway MUST integrate with OpenTelemetry SDK for OTLP export.
- Traces, metrics, and logs MUST be exported to the single configured OTLP endpoint.
- The endpoint MAY be an OpenTelemetry Collector sitting in front of the destination platform (VictoriaMetrics, Grafana Cloud, AWS, GCP, Azure); fan-out to multiple destinations is collector/platform responsibility, not the gateway's.
- The gateway MUST NOT export to multiple endpoints itself. (Dual export to object storage is removed.)

#### Scenario: Dual export
- **WHEN** a collector in front of the gateway forwards telemetry to multiple destination platforms
- **THEN** the gateway exports to its single configured endpoint only, and the collector fans out to the platforms

#### Scenario: Single-hop export to collector
- **WHEN** telemetry is enabled with a collector endpoint
- **THEN** the gateway exports traces, metrics, and logs to that endpoint only

#### Scenario: Export disabled
- **WHEN** telemetry is disabled
- **THEN** no telemetry is exported and no-op SDK handles are used

### Requirement: Data lifecycle is platform-owned
- Retention, downsampling, compression, tiering, and deduplication of exported telemetry MUST be configured in the destination platform or collector, not in the gateway.
- The gateway MUST NOT run cleanup jobs, compress, tier, or deduplicate telemetry data.

#### Scenario: Retention configured in platform
- **WHEN** the collector or platform applies retention and downsampling
- **THEN** the gateway performs no data lifecycle operations on exported telemetry

#### Scenario: Collector failure isolation
- **WHEN** the configured collector or endpoint is temporarily unavailable
- **THEN** the gateway continues serving requests and does not block on telemetry export
