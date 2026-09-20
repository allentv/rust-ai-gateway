## Prerequisites

- [ ] `k8s-helm-chart` change must be implemented first (provides Helm chart for gateway deployment in k3d)
- [ ] `telemetry-export` change must be implemented first (provides OTLP export pipeline to collectors)

## 1. OTel Collector Configuration

- [ ] 1.1 Create `config/observability/otel-collector-config.yaml` with OTLP receiver (gRPC + HTTP), Prometheus exporter, Loki exporter, and Tempo exporter; verify with `otelcol validate --config config/observability/otel-collector-config.yaml`
- [ ] 1.2 Add Prometheus remote write receiver to the Collector config so k6 metrics can be ingested; verify the config validates

## 2. Prometheus Configuration

- [ ] 2.1 Create `config/observability/prometheus.yml` with a scrape config targeting the OTel Collector's Prometheus exporter endpoint; verify `promtool check config config/observability/prometheus.yml` passes
- [ ] 2.2 Add a scrape job for the gateway's `/metrics` endpoint (if exposed) and for k6's Prometheus remote write; verify config validates

## 3. Loki Configuration

- [ ] 3.1 Create `config/observability/looki-config.yaml` with a single-instance filesystem-backed config (no S3/MinIO); verify Loki starts with `loki -config.file=config/observability/loki-config.yaml` (or via docker-compose health check)

## 4. Tempo Configuration

- [ ] 4.1 Create `config/observability/tempo-config.yaml` with single-instance local storage, OTLP receiver, and Prometheus metrics endpoint; verify Tempo starts and accepts traces on the OTLP port

## 5. Grafana Provisioning

- [ ] 5.1 Create `config/observability/grafana/provisioning/datasources/datasources.yaml` with Prometheus, Loki, and Tempo datasources pointing at the docker-compose service names; verify Grafana loads datasources on startup
- [ ] 5.2 Create `config/observability/grafana/provisioning/dashboards/dashboards.yaml` that loads the existing `dashboards/gateway.json`; verify the dashboard appears in Grafana with functional panels

## 6. Docker Compose

- [ ] 6.1 Create `docker-compose.observability.yml` with services: otel-collector, prometheus, grafana, loki, tempo; wire OTLP ports, Prometheus scrape, Grafana datasources; verify `docker compose -f docker-compose.observability.yml up -d` starts all services and health checks pass within 60 seconds
- [ ] 6.2 Add the gateway and mock-provider services to the compose file (or document running gateway on host and pointing OTLP at the Collector); verify a chat completion request through the gateway appears in Grafana panels
- [ ] 6.3 Add a `docker-compose.observability.yml` profile for load testing that includes k6; verify `docker compose --profile load up` starts k6 alongside the stack

## 7. k3d Cluster Scripts

- [ ] 7.1 Create `scripts/k3d-up.sh`: create k3d cluster, build gateway + mock-provider images, load into cluster, helm install with mock-provider config, wait for `/ready`; verify the script completes and `kubectl get pods` shows running gateway
- [ ] 7.2 Create `scripts/k3d-down.sh`: delete k3d cluster; verify clean teardown
- [ ] 7.3 Add observability sidecars to the k3d deployment (Prometheus + Grafana as pod deployments or helm subchart); verify Grafana is accessible via port-forward after k3d-up

## 8. Load Testing

- [ ] 8.1 Create `tests/load/constant-rate.js` k6 scenario: constant 10 RPS for 60 seconds against the gateway's `/v1/chat/completions` endpoint using mock-provider; verify k6 completes and Prometheus shows request metrics
- [ ] 8.2 Create `tests/load/ramp-up.js` k6 scenario: ramp from 1 to 50 RPS over 2 minutes, hold, ramp down; verify HPA scales pods during peak
- [ ] 8.3 Create `tests/load/spike.js` k6 scenario: baseline 5 RPS, sudden spike to 100 RPS for 30 seconds, return to baseline; verify metrics reflect the spike pattern
- [ ] 8.4 Create `scripts/load-test.sh` wrapper that accepts scenario name and target URL, runs k6 with Prometheus remote write output; verify `./scripts/load-test.sh constant-rate http://localhost:8080` produces results in Grafana

## 9. Scenario Replay

- [ ] 9.1 Create `scripts/replay-scenario.sh` that accepts a directory path and detects file types (OTLP JSON traces, Loki log exports, Tempo JSON); push traces to Tempo via OTLP HTTP, logs to Loki via push API; verify ingested data appears in Grafana explore
- [ ] 9.2 Add a `--dry-run` flag that validates dump files without ingesting; verify it reports file format and record count
- [ ] 9.3 Document supported dump formats and example usage in a README section in `scripts/`

## 10. E2E Test Harness

- [ ] 10.1 Create `tests/e2e/` directory with a test runner script that: starts the full stack (docker-compose or k3d), waits for readiness, runs test cases, tears down; verify `./tests/e2e/run.sh` completes with pass/fail output
- [ ] 10.2 Create `tests/e2e/cases/metrics.sh`: send 5 requests to gateway, query Prometheus for request_count, assert count == 5; verify test passes
- [ ] 10.3 Create `tests/e2e/cases/traces.sh`: send a request with `traceparent` header, query Tempo for matching trace, assert span exists; verify test passes
- [ ] 10.4 Create `tests/e2e/cases/logs.sh`: send a request that triggers a 4xx error, query Loki for error log entry, assert log contains request ID; verify test passes
- [ ] 10.5 Create `tests/e2e/cases/health.sh`: assert `/health` returns 200 and `/ready` returns 200; verify test passes
- [ ] 10.6 Add a `--ci` flag to the test runner for non-interactive mode (exit code 0 on pass, 1 on failure, teardown on failure); verify exit codes are correct

## 11. Documentation and Cutover

- [ ] 11.1 Add a `LOCAL-DEV.md` or section in README documenting: prerequisites (Docker, k3d, k6, helm), quick start (docker-compose up), k3d cluster usage, load testing, scenario replay, E2E tests
- [ ] 11.2 Add `scripts/` executable permissions and verify all scripts have `#!/usr/bin/env bash` + `set -euo pipefail`
- [ ] 11.3 Verify `mise run check` still passes (no Rust code changes, but scripts should not break anything)
