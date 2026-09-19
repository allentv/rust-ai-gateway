## Why

The `telemetry-storage` spec makes the gateway own a RustFS object-storage warehouse — cleanup jobs, compression, cold tiering, deduplication, multi-cloud routing. The gateway's actual deployment target is an existing observability platform (Grafana Cloud + VictoriaMetrics, and cloud-provider stacks behind an OpenTelemetry Collector), and the gateway should stay a thin producer: emit OTLP to one endpoint and forget. Gateway-owned storage duplicates what the platform already does and adds operational responsibility the gateway shouldn't carry.

## What Changes

- **Re-scope `telemetry-storage`** from "gateway runs an object-storage archive" to "gateway exports OTLP to the configured endpoint (collector or platform)".
- **BREAKING** removal of gateway-owned storage requirements: `RustFSClient`, the `TelemetryStorage` trait (`store_trace`/`store_metric`/`store_log`/`query_*`/`cleanup`), the provider list (`s3`/`azure`/`gcp`/`minio`/`b2`/`r2`), the date-based data layout, retention policies (`days`/`move_to_cold`/`compress_after`), cost optimization (multi-cloud routing, tiering, dedup), and dual export. Fan-out, retention, tiering, and dedup become collector/platform configuration.
- Collector-in-front becomes the supported deployment: gateway → OTLP → collector → VictoriaMetrics / Grafana Cloud / AWS (ADOT, SigV4) / GCP / Azure. Provider integration is outside gateway scope.
- Add OTLP/HTTP transport: `http-proto` feature on `opentelemetry-otlp`; `protocol: grpc | http` on `TelemetryConfig` (default `grpc`).
- Add export headers to `TelemetryConfig` (bearer tokens, Grafana Cloud instance-id auth) with `${ENV_VAR}` substitution.
- Keep: OTLP pipeline existing behavior, disabled = no-op handles, `service_name` resource attribute.

## Capabilities

### New Capabilities

None. The capability path `telemetry-storage` is kept stable even though its substance becomes export, to avoid orphaning references from `observability` and config docs.

### Modified Capabilities

- `telemetry-storage`: requirements re-scoped from gateway-owned object-storage archive to single-hop OTLP export; gateway-owned storage, retention, and cost-optimization requirements removed.

## Impact

- `crates/gateway-config/src/schema.rs` — `TelemetryConfig`: add `protocol`, `headers`.
- `crates/gateway-core/src/telemetry/mod.rs` — HTTP transport support, exporter header wiring; OTLP/gRPC path unchanged.
- `Cargo.toml` (workspace) — `opentelemetry-otlp` gains `http-proto` feature.
- `config/default.yaml`, `config/example.yaml` — telemetry section documents `protocol` and `headers`.
- `openspec/specs/telemetry-storage/spec.md` — rewritten delta applied on sync.
- Tests: `telemetry/mod.rs` tests (disabled no-op, header/env substitution, protocol selection), gateway-config schema tests.
- No new dependencies beyond enabling an existing crate's feature.