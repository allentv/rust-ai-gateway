## Why

The k8s deployment is six unchecked kompose-generated manifests that cannot be deployed as written: the image ref is a placeholder (`ghcr.io/yourorg/...`), the ConfigMap/Secret env vars are mostly dead (the app reads config only from `/app/config/default.yaml` with `${VAR}` substitution), the `/ready` probe fails with placeholder keys so pods never become Ready, and nothing in CI applies or validates any of it. There is no way to answer "does the deployment work?".

## What Changes

- **Add a Helm chart** for the gateway, replacing the raw `k8s/` manifests. Chart covers deployment (2 replicas, `/health` + `/ready` probes, non-root security context), service, config, secrets, optional HPA, and ingress.
- Image tag, provider API keys, gateway config, replica count, resource requests, and probe settings become `values.yaml` inputs — no more hardcoded/ignored literals.
- **Ingress via Kubernetes Gateway API** (`Gateway` + `HTTPRoute` resources), replacing the NGINX-ingress-specific manifest. Ingress is disabled by default (test environments exercise the Service directly).
- **Add an offline k8s smoke test** (`scripts/k8s-smoke.sh`): provisions a `kind` cluster, builds gateway + mock-provider images, loads them, `helm install`s, waits for `/ready`, then curls `/health`, `/ready`, and a `/v1/chat` round-trip through the Service. Works with no internet: mock-provider stands in for OpenAI/Anthropic via a bench-style config override.
- **Wire the smoke test into CI** once proven locally (job in CI workflow; exact trigger/strategy finalized in design).
- **BREAKING**: remove `k8s/deployment.yaml`, `service.yaml`, `configmap.yaml`, `secret.yaml`, `ingress.yaml`, `hpa.yaml` — superseded by the chart. No existing consumer references them in repo, CI, or docs.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `production-readiness`: the **Kubernetes deployment** requirement (raw manifests) is rewritten around a Helm chart with values-driven config/secrets, Kubernetes Gateway API ingress, and the offline smoke test; the **CI/CD pipeline** requirement gains k8s deployment verification.

## Impact

- `k8s/` directory removed; Helm chart added (chart templates, values, README).
- `scripts/k8s-smoke.sh` (new) + GitHub Actions CI job.
- Test harness reuses existing `mock-provider` crate/Dockerfile and bench-style config pattern — no Rust production-code changes.
- Docs: chart usage notes in repo README (or RUNBOOK) — not part of this change's spec delta.