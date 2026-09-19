## Why

The gateway ships multi-arch binaries (launch P0: "users shouldn't compile") and OCI images, but every deployment asset targets Docker or Kubernetes. VM and serverless users — AWS Fargate/ECS, EC2 static instances, later Cloud Run/ACI — have no supported run story: the listen port ignores the platform `PORT` env convention, statelessness is accidental rather than contractual, and there is no systemd/instance recipe. Since binary distribution is the core launch path, a non-k8s deployment contract closes the last deployment gap.

## What Changes

- **New `non-k8s-deployments` capability** defining the runtime contract for non-k8s platforms:
  - Port resolution: when the `PORT` env var is set, it overrides the configured listen port (ECS/Fargate, Cloud Run, EC2, and ACI all inject `PORT`).
  - Stateless contract: no writable local filesystem required — in-memory cache, S3-compatible telemetry storage, config read-only.
  - Env-driven configuration: `${ENV_VAR}` substitution (already supported) is the expected mechanism; keys come from platform secrets managers as env vars.
  - Lifecycle: `/health` + `/ready` probes and SIGTERM graceful shutdown (already implemented) are the platform contract; verified by tests.
  - Multi-instance semantics: document that memory cache and in-memory rate limiters are per-process (same as k8s replicas), so scaled instances share no cache/limits without a shared backend.
- **EC2/static-instance support**: systemd unit file, install/update recipe, binary + config layout. Runs the shipped binary, no Docker required.
- **AWS + GCP container guidance**: ECS/Fargate task definition and Cloud Run service, both with Secrets-Manager/env wiring and health checks; ACI remains a later target. The contract is written platform-neutral so ACI can be added as a follow-up.
- **Implementation**: `PORT` override in gateway-api listener setup; tests proving override, default-when-absent, and graceful shutdown; smoke verification on a real EC2/Cloud Run shape is out of scope — local binary + systemd-style launch verification in CI covers it.
- **BREAKING**: none. Additive capability; existing Docker/k8s behavior unchanged.

## Capabilities

### New Capabilities

- `non-k8s-deployments`: runtime contract for running the gateway on serverless containers and static instances — port override via `PORT`, stateless/read-only operation, env-driven config, health/readiness/shutdown lifecycle, and documented multi-instance semantics. AWS (Fargate/ECS, EC2) and GCP Cloud Run in scope; ACI a later target.

### Modified Capabilities

_None._ (IaC provisioning stays with the aspirational `terraform-provider` spec — separate concern, separate change.)

## Impact

- `gateway-api` hot loop: `main.rs` listen address resolution gains `PORT` env override (small, additive).
- Tests: port override, absent-`PORT` default, readiness/shutdown lifecycle on non-k8s shapes.
- New docs/recipe: `docs/deployment` or RUNBOOK section for EC2 + systemd and ECS/Fargate; `systemd` unit sample in repo (e.g. `packaging/` or documented inline).
- CI: smoke verification that the binary starts with `PORT` override and answers `/health`.
- No provider, config-schema, or cache changes.