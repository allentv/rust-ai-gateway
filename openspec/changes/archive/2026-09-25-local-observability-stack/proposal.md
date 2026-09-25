## Why

Enterprise customers deploy the gateway in K8s clusters with full observability stacks (Prometheus, Grafana, Loki, Tempo). When they report issues, they send trace stacks, logs, and metrics dumps for a specific time window. There is currently no way to replay those scenarios locally — the gateway has no Dockerfile-based local cluster, no observability pipeline, and no load generator. This blocks both customer support (replicating issues) and E2E testing (validating behavior under observable conditions).

## What Changes

- **Add `docker-compose.observability.yml`**: OTel Collector, Prometheus, Grafana (with pre-loaded dashboard), Loki, Tempo — all wired to receive OTLP from the gateway.
- **Add `scripts/k3d-up.sh` / `k3d-down.sh`**: Create/destroy a local k3d cluster with the gateway Helm chart deployed, providers pointed at mock-provider, and observability sidecars.
- **Add `scripts/load-test.sh` + k6 scenarios**: Configurable load generation (constant rate, ramp-up, spike) against the deployed gateway, with results pushed to Prometheus.
- **Add `scripts/replay-scenario.sh`**: Tool to ingest customer-provided trace/log dumps (OTLP JSON, Loki export, Tempo JSON) into the local stack for dashboard exploration.
- **Add E2E test harness**: `tests/e2e/` directory with a test runner that spins up the stack, fires requests, and asserts on metrics/traces/logs via Prometheus/Grafana APIs.
- **Add Grafana provisioned datasource config**: Prometheus, Loki, Tempo pre-configured so dashboards work immediately.

## Capabilities

### New Capabilities

- `local-observability-stack`: Full local observability pipeline (metrics, logs, traces) with load generation, scenario replay, and E2E test harness.

### Modified Capabilities

- `observability`: adds requirement for local development stack that reuses the OTLP export pipeline for debugging and testing.
- `production-readiness`: adds requirement for E2E test harness that validates gateway behavior under observable conditions.

## Impact

- New files: `docker-compose.observability.yml`, `scripts/k3d-{up,down}.sh`, `scripts/load-test.sh`, `scripts/replay-scenario.sh`, `tests/e2e/`, `config/observability/` (Prometheus, Grafana, Loki, Tempo configs).
- Depends on: `k8s-helm-chart` (Helm chart for gateway deployment), `telemetry-export` (OTLP export pipeline).
- No Rust production code changes — infrastructure and tooling only.
- k3d required locally (Docker already present); k6 required for load testing.
