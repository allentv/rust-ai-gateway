## Context

The gateway is a single stateless container (`gateway-api` binary, in-memory cache by default, config from `/app/config/default.yaml` with `${ENV_VAR}` substitution). Current `k8s/` manifests are kompose-generated, unvalidated by CI, and broken (placeholder image, dead env vars, `/ready` coupled to real provider keys). The repo already has: multi-arch OCI builds in release.yml, a `mock-provider` crate with its own Dockerfile (used by docker-compose.bench.yml with MOCK_* envs and bench-style config), and a `production-readiness` spec whose Kubernetes-deployment and CI/CD requirements this change rewrites.

Ingress decision (user): Kubernetes Gateway API (`gateway.networking.k8s.io/v1` CRDs — `GatewayClass`, `Gateway`, `HTTPRoute`) replaces the old NGINX-ingress manifest. Gateway API is implementation-agnostic: any conformant controller (Envoy Gateway, NGINX Gateway Fabric, Traefik, Istio, GKE, EKS…) consumes the same CRDs; the `GatewayClass.controllerName` selects which.

## Goals / Non-Goals

**Goals:**
- Helm chart replaces `k8s/` with one render source for Deployment, Service, ConfigMap, Secret, optional HPA, optional Gateway API ingress.
- Offline k8s smoke test: kind + gateway + mock-provider, no internet needed, asserts `/health`, `/ready`, chat round-trip.
- CI wiring after local proof.
- Fix the identified deployment bugs in the artifacts (image ref, dead env vars, probe coupling) while keeping the fix surface test-only — no Rust production-code changes.

**Non-Goals:**
- No serverless-runtime support (Fargate/ECS, Cloud Run, GCE/GKE). Those are different deployment shapes with different IaC; the `terraform-provider` spec is the eventual home for AWS/GCP modules. The OCI image is platform-agnostic, so nothing here forecloses it.
- No Kubernetes operator, no multi-tenancy, no chart publishing to a Helm registry (single-repo chart consumed by users via `helm install ./helm`).
- No change to app behavior, config schema, or endpoints.

## Decisions

### D1: Helm chart as a single releaseable unit, not per-resource templates
Chart layout: `helm/` with `Chart.yaml`, `values.yaml`, `templates/_deployment.yaml`, `_service.yaml`, `_configmap.yaml`, `_secrets.yaml`, `_hpa.yaml`, `_gateway-api.yaml`, and a `README.md`. All resources rendered from one values file.
- **Why**: one values source fixes the dead-env-var class of bug by construction — the ConfigMap template only emits variables the chart explicitly maps. Secrets go to Kubernetes-managed Secret (from values or an existing secret name), never inline in charts.
- **Alternative considered**: keep raw manifests + envsubst script. Rejected: no rendering validation, no values abstraction, duplicates the same bugs.
- **Alternative considered**: per-resource chart + umbrella chart for gateway/subchart for redis. Rejected: gateway is the only workload; compose's redis is optional and out of scope — keep one chart.

### D2: Ingress via Kubernetes Gateway API, controller-agnostic and off by default
Values: `ingress.enabled: false`, `ingress.gatewayClassControllerName` (maps to `GatewayClass.spec.controllerName`), `ingress.hostname`, `ingress.port`. When enabled the chart emits `GatewayClass` (optional — many operators pre-install one), `Gateway`, and `HTTPRoute` referencing a configurable controller name so any conformant implementation in the cluster adopts them.
- **Why**: matches user's replacement decision and the CRDs' portability principle; works whether the operator already runs Envoy Gateway or Istio, or installs one.
- **Alternative considered**: NGINX Ingress Controller CRDs (status quo). Rejected by user; also NGINX's own Gateway API entry (NGINX Gateway Fabric) supersedes it.
- **Alternative considered**: default `enabled: true` + bundle Envoy Gateway as subchart. Rejected: smoke tests exercise the Service directly; forcing a controller into every install contradicts "works with what the cluster already has."

### D3: Smoke test = kind + helm install + mock-provider sidecar (offline)
`scripts/k8s-smoke.sh`: `kind create` → build `gateway` image + `mock-provider` image → `kind load` both → `helm install` gateway chart with a bench-style overlay values (`helm install -f k8s-smoke.values.yaml`) pointing providers at the mock service URL → wait for `/ready` → curl `/health`, `/ready`, and `/v1/chat/completions` through the Service (`kubectl port-forward` or `svc` endpoint) asserting 200.
- **Why**: mock-provider already exists with a Dockerfile and MOCK_* envs; bench.yaml proves the config pattern. Fully offline = CI-safe and hermetic. The readiness-probe coupling ([4]) is fixed by the smoke overlay config, not a code change — `/ready` hits mock endpoints that answer 200.
- **Alternative considered**: minikube. Rejected: heavier CI footprint, slower; kind is the standard CI k8s. Local dev can still use minikube manually.
- **Alternative considered**: run the smoke test against real OpenAI/Anthropic. Rejected: flaky, costly, non-hermetic.

### D4: Chart validation gates before live install
Order of checks in CI/local: `helm lint` + `helm template --validate` (catches YAML/schema), then `kubectl apply --dry-run` semantics if practical, then live smoke. Static gates run in seconds; the live job is the slow one.
- **Why**: fails fast on chart syntax without a cluster; only the real smoke catches wiring errors.

### D5: Secrets via values with explicit escape hatch, no placeholders
`values.yaml` has `gateway.secrets.providerApiKeys` (empty by default) and `gateway.existingSecret` (name of an externally managed Secret). Rendering fails validation if neither is set — no `yourorg`-style placeholders can ship. Smoke test sets its own dummy keys (mock provider ignores them).
- **Why**: removes bug [1]'s class (placeholder values) by construction and keeps real keys out of the repo.

### D6: CI job mirrors the local script
GitHub Actions job `k8s-smoke` on ubuntu-latest: install kind/helm → build images (cached) → run `scripts/k8s-smoke.sh` with `--ci` flag (no interactive prompts, teardown on failure). Runs on PRs and main, so the CI/CD requirement's new "k8s deployment smoke test" clause is met.
- **Why**: one script, two callers; the script is the source of truth, CI just invokes it.

## Risks / Trade-offs

- [kind-on-GitHub-Actions resource limits] → keep image build lean (existing Dockerfiles), use kind's `--retain` off by default; if flaky, move smoke to a scheduled/on-demand job instead of per-PR.
- [`/ready` depends on mock-provider being healthy first] → smoke harness waits on mock `/health` before gateway install; overlay values keep probe timeouts sane.
- [Gateway API CRDs must exist in cluster for ingress-enabled installs] → chart documents installing CRDs (kubectl apply from gateway-api release) or using a pre-provisioned GatewayClass; smoke test keeps `ingress.enabled: false` so it doesn't depend on a controller.
- [HPA in smoke test meaningless] → overlay disables HPA; HPA template is validated by render, live behavior is operator's cluster concern.
- [Removing k8s/ may break out-of-tree consumers] → nothing in repo/CI/docs references them (verified); call the removal out in release notes.

## Migration Plan

1. Land chart + smoke script (no CI) — repo deploys nothing new; old `k8s/` still present.
2. Run smoke locally, fix until green.
3. Wire CI job.
4. Final PR: delete `k8s/` manifests, update README/RUNBOOK deployment section to point at `helm/`.

Rollback: chart is additive; reverting the removal PR restores the old manifests. No data migration (stateless app).

## Open Questions

- None that change the specs or approach. (Chart registry publishing and serverless IaC are tracked separately under distribution/terraform-provider considerations.)