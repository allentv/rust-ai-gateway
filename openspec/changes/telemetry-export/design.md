# Design — Telemetry Export (collector-in-front)

## Context

The gateway today builds OTLP/gRPC trace + metrics pipelines in `crates/gateway-core/src/telemetry/mod.rs` from `TelemetryConfig { enabled, endpoint, service_name }` (`crates/gateway-config/src/schema.rs`). `opentelemetry-otlp` is wired with only `grpc-tonic`; the default endpoint is `http://localhost:4317`; disabled telemetry returns no-op SDK handles. The deployment target is an existing observability stack (Grafana Cloud + VictoriaMetrics, plus cloud-provider stacks) fronted by an OpenTelemetry Collector. Motivation: see proposal.md — Why.

## Goals / Non-Goals

**Goals**
- Gateway emits OTLP to exactly one configured endpoint; nothing else.
- `protocol: grpc | http` selectable (grpc default) and `headers` for authentication, both with `${ENV_VAR}` substitution like the rest of config.
- Zero new dependencies: enable `http-proto` on the already-used `opentelemetry-otlp`.
- Existing behavior preserved: gRPC default, disabled = no-op handles, `service_name` resource attribute.

**Non-Goals**
- Multiple export endpoints, per-destination config, or gateway-side fan-out.
- Provider-specific integration (AWS SigV4 signing, GCP credential chains, etc.) — collector's job.
- Custom buffering/retry beyond OpenTelemetry SDK exporter defaults.
- Collector, VictoriaMetrics, or Grafana Cloud configuration (documented, not shipped).

## Decisions

1. **Single OTLP hop to a collector, always.**
   All target platforms are reachable through their standard collectors (otelcol/ADOT, Google/GCP exporter, Azure Monitor exporter) or native OTLP endpoints. AWS OTLP endpoints require SigV4 request signing, which an OTLP SDK exporter cannot perform — a collector is mandatory for AWS and sufficient for every other target. One hop keeps auth, buffering, retry, and fan-out in a single place, matching the "thin producer" constraint.
   *Alternative rejected*: gateway exporters per destination — adds the exact responsibilities we're removing, and is impossible for AWS without a collector anyway.

2. **Extend `TelemetryConfig` with `protocol` and `headers`; keep one `endpoint`.**
   `endpoint` already exists. `protocol` (default `grpc`) switches the transport; `headers` (map of string→string) carries bearer tokens / Grafana Cloud instance auth, resolved through the existing `${ENV_VAR}` config substitution. All three are optional with defaults, so existing configs are unaffected.

3. **Enable `http-proto` on the existing `opentelemetry-otlp` crate rather than adding an exporter.**
   It is the same SDK's supported HTTP transport, preserving the pipeline code shape for both protocols.
   *Alternative rejected*: hand-rolled reqwest-based OTLP/HTTP exporter — reimplements encoding/batching/retry for no gain.

4. **Export failure must not affect request serving.**
   OTel SDK exporters run asynchronously and retry with backoff by default; init only fails on misconfiguration (bad endpoint/protocol), which surfaces at startup. No gateway-side buffering or disk spool — an unavailable collector means dropped telemetry until it returns, which is the accepted trade for zero gateway state.
   *Alternative rejected*: local spool-and-flush — adds disk state, replay complexity, and cleanup: precisely the responsibilities being removed.

## Risks / Trade-offs

- [AWS/GCP OTLP unreachable without a collector in front] → By design; documented as a supported-deployment requirement (collector-in-front). Non-goal.
- [OTLP/HTTP endpoints commonly need TLS (`https://`) and port 4318] → `endpoint` is user-supplied and passed through; docs show both gRPC (4317) and HTTP (4318) examples.
- [Header tokens must never appear in logs] → Telemetry init must not log config values or headers; add an explicit note in implementation and a test that init emits no credential-bearing log lines (covered in tasks).
- [Config growth: 2 new optional fields] → Additive, defaults preserve all existing configs; no breaking change.

## Migration Plan

1. Add `protocol` + `headers` to `TelemetryConfig` with defaults (`grpc`, empty) — existing configs parse unchanged.
2. Enable `http-proto` on `opentelemetry-otlp` in the workspace manifest; wire protocol/headers in `telemetry/mod.rs`.
3. Update `config/example.yaml` telemetry section with grpc/http + headers examples.
4. Rollback: revert the crates/config changes; older binaries keep working against gRPC endpoints.

## Open Questions

- OTLP/HTTP gzip compression knob (SDK supports it) — defer; additive later without spec or task changes.