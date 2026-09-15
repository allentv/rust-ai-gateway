# Telemetry Storage with RustFS

## Purpose
Implement a pluggable storage backend for observability data (metrics, traces, logs) using RustFS for S3-compatible interoperability across cloud providers, enabling cost-effective, multi-cloud telemetry storage.

## Requirements

### Requirement: RustFS client integration
- The gateway MUST provide a `RustFSClient` for S3-compatible object storage.
- The client MUST support configuration for `endpoint`, `region`, `access_key`, `secret_key`, `bucket`, and `prefix`.
- The client MUST use environment variable substitution for sensitive credentials.

#### Scenario: RustFS client initialization
- **WHEN** telemetry storage is configured with S3 credentials
- **THEN** the client initializes and connects to the storage endpoint

#### Scenario: Environment variable substitution
- **WHEN** credentials use `${AWS_ACCESS_KEY_ID}` syntax
- **THEN** the values are resolved from environment variables

### Requirement: Pluggable storage backend
- The gateway MUST define a `TelemetryStorage` trait with async methods: `store_trace`, `store_metric`, `store_log`, `query_traces`, `query_metrics`, `query_logs`, and `cleanup`.
- The trait MUST be `Send + Sync` for concurrent access.

#### Scenario: TelemetryStorage trait is implemented
- **WHEN** a storage backend implements the `TelemetryStorage` trait
- **THEN** it provides store and query methods for traces, metrics, and logs

### Requirement: Supported cloud providers
- The gateway MUST support the following storage providers: `s3` (AWS), `azure` (Azure Blob), `gcp` (GCP Cloud Storage), `minio` (self-hosted), `b2` (Backblaze), `r2` (Cloudflare).
- All providers MUST use the S3-compatible API through RustFS.

#### Scenario: AWS S3 storage
- **WHEN** config specifies `provider: "s3"` with AWS credentials
- **THEN** telemetry data is stored in S3

#### Scenario: Cloudflare R2 storage
- **WHEN** config specifies `provider: "r2"` with R2 credentials
- **THEN** telemetry data is stored in R2 with no egress fees

### Requirement: Data organization
- Traces MUST be organized by date: `{prefix}/traces/{YYYY}/{MM}/{DD}/{trace_id}.json`
- Metrics MUST be organized by name and date: `{prefix}/metrics/{metric_name}/{YYYY}/{MM}/{DD}.json`
- Logs MUST be organized by date: `{prefix}/logs/{YYYY}/{MM}/{DD}/{log_id}.json`

#### Scenario: Trace storage organization
- **WHEN** a trace is stored
- **THEN** it is saved to the correct date-based path

#### Scenario: Metric storage organization
- **WHEN** a metric is stored
- **THEN** it is saved under the metric name and date

### Requirement: Retention policies
- The gateway MUST support configurable retention policies for traces, metrics, and logs.
- Retention MUST support `days`, `move_to_cold`, `compress_after`, and `aggregation` options.
- A `cleanup` method MUST remove data older than retention days.

#### Scenario: Trace retention
- **WHEN** traces older than retention_days exist
- **THEN** cleanup removes them

#### Scenario: Log compression
- **WHEN** logs older than compress_after days exist
- **THEN** they are gzipped to reduce storage costs

### Requirement: Cost optimization
- The gateway MUST support multi-cloud routing to cheapest provider.
- The gateway MUST support intelligent tiering (hot → cold storage).
- The gateway MUST compress logs and traces before storage.
- The gateway MUST deduplicate identical spans/metrics.

#### Scenario: Multi-cloud routing
- **WHEN** multiple storage providers are configured
- **THEN** data is routed to the cheapest available provider

#### Scenario: Data deduplication
- **WHEN** identical traces are stored
- **THEN** only one copy is persisted

### Requirement: Telemetry storage configuration
- Configuration MUST support `enabled`, `provider`, `bucket`, `prefix`, `region`, credentials, and `endpoint`.
- Retention configuration MUST be nested under `retention` with per-type settings.

#### Scenario: Telemetry storage config
- **WHEN** telemetry storage is enabled with S3 provider
- **THEN** the system initializes with the specified bucket and credentials

#### Scenario: Telemetry storage disabled
- **WHEN** telemetry storage is disabled
- **THEN** no data is persisted to object storage

### Requirement: OTLP exporter integration
- The gateway MUST integrate with OpenTelemetry SDK for OTLP export.
- Traces, metrics, and logs MUST be exported to configured OTLP endpoint.
- Storage backend MUST work alongside OTLP export (dual export).

#### Scenario: Dual export
- **WHEN** both OTLP and storage are configured
- **THEN** telemetry data is exported to both destinations
