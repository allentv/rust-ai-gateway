## Context

The gateway is a stateless Rust binary that exports OTLP (traces, metrics, logs) to a configured endpoint. It runs in K8s via a Helm chart (planned in `k8s-helm-chart` change). The repo has a Dockerfile (multi-stage, non-root), a mock-provider with its own Dockerfile, and a Grafana dashboard JSON (`dashboards/gateway.json`). There is no docker-compose for observability, no local cluster automation, no load generator, and no E2E test framework.

Enterprise customers deploy behind observability stacks (Prometheus + Grafana + Loki + Tempo, or vendor equivalents). When they report issues, they send trace stacks, log exports, and metric dumps. Replicating these scenarios locally requires the same pipeline.

## Goals / Non-Goals

**Goals:**
- One-command local stack: gateway + mock-provider + OTel Collector + Prometheus + Grafana + Loki + Tempo.
- One-command k3d cluster: k3d + Helm chart + mock-provider + observability sidecars.
- Load testing with k6: constant rate, ramp-up, spike scenarios; results visible in Grafana.
- Scenario replay: ingest customer OTLP/Log/Trace dumps into the local stack.
- E2E test harness: spin up stack, fire requests, assert on Prometheus/Loki/Tempo APIs, tear down.
- All components work offline (mock-provider stands in for real providers).

**Non-Goals:**
- Vendor-specific observability stacks (Datadog, New Relic, Dynatrace) — users configure their own export endpoints.
- Production-grade HA for observability components — this is a local development/debugging tool.
- Real provider integration in E2E tests — mock-provider handles all traffic.
- Load testing beyond local capacity (no distributed load generation).

## Decisions

### D1: docker-compose for observability, k3d for K8s
Two deployment modes:
1. **docker-compose** (`docker-compose.observability.yml`): Prometheus, Grafana, Loki, Tempo, OTel Collector. For developers who want observability without K8s. Gateway runs on host or in docker-compose.
2. **k3d** (`scripts/k3d-up.sh`): k3d cluster + Helm chart + mock-provider + observability sidecars. Full K8s simulation.

- **Why**: docker-compose is faster to iterate on (no K8s overhead); k3d validates the actual deployment path. Both share the same OTel Collector config and Grafana dashboards.
- **Alternative considered**: k3d-only. Rejected: too slow for quick config iteration; docker-compose starts in 5 seconds vs 30+ for k3d.

### D2: OTel Collector as the single ingestion point
All telemetry flows: Gateway → OTel Collector → backends (Prometheus for metrics, Loki for logs, Tempo for traces). The Collector handles protocol translation, batching, and routing.

- **Why**: matches enterprise deployment patterns; the Collector is the standard entry point; gateway stays a thin OTLP producer.
- **Alternative considered**: Gateway pushes directly to Prometheus/Loki/Tempo. Rejected: couples gateway to multiple backends; Collector provides a single endpoint.

### D3: k6 for load generation
k6 scripts in `tests/load/` with scenarios defined in JavaScript. Results pushed to Prometheus via k6's Prometheus remote write output.

- **Why**: k6 is widely adopted, has Prometheus integration, scriptable scenarios, and a clean CLI. Alternative: wrk2 (no Prometheus integration), locust (Python dependency).
- **Alternative considered**: Rust-native load tool. Rejected: unnecessary complexity; k6 is the industry standard for HTTP load testing.

### D4: Grafana provisioning for zero-config dashboards
Grafana datasources (Prometheus, Loki, Tempo) and the gateway dashboard are provisioned via YAML files in `config/observability/grafana/provisioning/`. No manual dashboard import needed.

- **Why**: the dashboard JSON already exists (`dashboards/gateway.json`); provisioning makes it available immediately on startup.

### D5: Scenario replay via OTLP ingestion
Customer dumps (OTLP JSON, Loki export, Tempo JSON) are ingested using each backend's native API:
- Traces → Tempo via Tempo's `/api/traces/put` or OTLP gRPC push
- Logs → Loki via Loki's `/loki/api/v1/push`
- Metrics → Prometheus via remote write or `/api/v1/write`

The replay script (`scripts/replay-scenario.sh`) accepts a directory of dump files and pushes them to the appropriate backend.

- **Why**: each backend has a native ingestion API; no need for a custom abstraction layer.
- **Alternative considered**: Normalize all dumps to OTLP and re-export through the Collector. Rejected: adds latency and complexity; direct ingestion is simpler and preserves original timestamps.

### D6: E2E tests use HTTP APIs for assertion
E2E tests send requests to the gateway, then query Prometheus (metrics), Loki (logs), and Tempo (traces) via their HTTP APIs to assert outcomes. No custom assertion library — standard HTTP clients + jq/curl for CI, or a test framework (bats, or Rust integration tests) for structured assertions.

- **Why**: keeps the test harness simple and language-agnostic; the observability APIs are the source of truth.
- **Alternative considered**: Custom test framework with gRPC. Rejected: over-engineered; HTTP APIs are sufficient.

## Risks / Trade-offs

- [k3d requires Docker] → documented prerequisite; docker-compose mode works without k3d for developers who only need observability.
- [k6 must be installed separately] → documented in setup; load testing is opt-in.
- [Customer dumps may be in varying formats] → replay tool handles OTLP JSON natively; other formats require manual conversion (documented).
- [Grafana provisioning may conflict with existing Grafana instances] → uses non-default ports (3000 → 3100 for Grafana, or configurable).
- [E2E tests depend on timing (metrics propagation delay)] → tests use polling with configurable timeouts (default 30s).
