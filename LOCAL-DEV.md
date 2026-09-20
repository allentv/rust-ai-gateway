# Local Development Guide

## Prerequisites

| Tool | Required for | Install |
|------|-------------|---------|
| Docker | All local dev | [docker.com](https://docs.docker.com/get-docker/) |
| Helm | k3d cluster | `brew install helm` or [helm.sh](https://helm.sh/docs/intro/install/) |
| k3d | K8s cluster | `curl -s https://raw.githubusercontent.com/k3d-io/k3d/main/install.sh \| bash` |
| kubectl | K8s management | `brew install kubectl` or [kubernetes.io](https://kubernetes.io/docs/tasks/tools/) |
| k6 | Load testing | `brew install k6` or [grafana.com/docs/k6](https://grafana.com/docs/k6/latest/set-up/install-k6/) |

## Quick Start — Docker Compose

Start the full observability stack (OTel Collector, Prometheus, Grafana, Loki, Tempo) with the gateway and mock-provider:

```bash
docker compose -f docker-compose.observability.yml up -d
```

| Service | URL | Credentials |
|---------|-----|-------------|
| Gateway | http://localhost:8080 | — |
| Mock Provider | http://localhost:8081 | — |
| Grafana | http://localhost:3000 | admin/admin |
| Prometheus | http://localhost:9090 | — |
| OTel Collector | OTLP gRPC :4317, HTTP :4318 | — |

Test the gateway:

```bash
curl http://localhost:8080/health
curl http://localhost:8080/ready
curl -X POST http://localhost:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"gpt-4o","messages":[{"role":"user","content":"Hello"}]}'
```

## K3d Cluster

For full Kubernetes simulation with Helm chart deployment:

```bash
# Start cluster + deploy everything
./scripts/k3d-up.sh

# Port-forward to access services
kubectl port-forward -n gateway svc/gateway 8080:8080 &
kubectl port-forward -n gateway svc/grafana 3000:3000 &

# Tear down
./scripts/k3d-down.sh
```

## Load Testing

Run k6 load scenarios against the gateway:

```bash
# Constant rate (10 RPS for 60s)
./scripts/load-test.sh constant-rate http://localhost:8080

# Ramp up (1→50 RPS over 2 minutes)
./scripts/load-test.sh ramp-up http://localhost:8080

# Spike (5→100→5 RPS)
./scripts/load-test.sh spike http://localhost:8080
```

Results appear in Grafana dashboards automatically.

## Scenario Replay

Ingest customer-provided trace/log dumps:

```bash
# Dry run (validate without ingesting)
./scripts/replay-scenario.sh /path/to/dumps --dry-run

# Ingest
./scripts/replay-scenario.sh /path/to/dumps
```

Supported formats:
- `*-traces.json` or `*.otlp.json` → OTLP traces → Tempo
- `*-loki.json` → Loki log export → Loki
- `*-tempo.json` → Tempo traces → Tempo

## E2E Tests

```bash
# Full run (starts stack, runs tests, tears down)
./tests/e2e/run.sh

# CI mode (exit 0/1, teardown on failure)
./tests/e2e/run.sh --ci

# Skip setup if stack is already running
./tests/e2e/run.sh --skip-setup
```

Test cases:
- `health.sh` — verifies `/health` and `/ready` return 200
- `metrics.sh` — sends 5 requests, checks Prometheus
- `traces.sh` — sends traced request, checks Tempo
- `logs.sh` — triggers 4xx error, checks Loki
