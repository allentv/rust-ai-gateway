## Context

The gateway resolves its listen address in `gateway-api/src/main.rs` from `config.server.host:config.server.port`; no `PORT` env handling exists (verified by grep — the only env reads in the codebase are `${VAR}` config substitution in gateway-config and mock-provider's `MOCK_*`). It already satisfies most of the target contract by construction: stateless (in-memory cache, RustFS/S3-compatible telemetry storage), non-root Docker runtime, `/health` + `/ready` endpoints, SIGTERM graceful shutdown via `shutdown_signal()` + `with_graceful_shutdown()`, multi-arch releases. Cloud Run's platform contract (PORT injection, configurable `/health` check, SIGTERM + grace period, read-only FS except `/tmp`) matches this shape. The gaps are: `PORT` override, a documented instance recipe, AWS + GCP deployment docs, and making the stateless/lifecycle properties *tested contracts* instead of accidents.

## Goals / Non-Goals

**Goals:**
- `PORT` env override in the listener path, additive and backward compatible.
- Test coverage proving: override, default-when-absent, graceful shutdown, env-substitution failure mode.
- Shipped artifacts: systemd unit sample, EC2/AWS-ECS/Fargate + GCP Cloud Run docs, multi-instance semantics documented.
- AWS + GCP Cloud Run in scope; contract written so ACI adds without requirement changes.

**Non-Goals:**
- No IaC (Terraform/AWS/GCP modules) — that's the `terraform-provider` spec, separate change.
- No Kubernetes changes (k8s chart is its own change).
- No real-cloud smoke tests in CI — verification is local binary-level (PORT override, probes, shutdown); real EC2/Cloud Run validation is a manual follow-up, not CI.
- No Azure Container Apps support yet — documented as follow-up under the same contract.
- No config schema changes, no provider changes, no cache changes.

## Decisions

### D1: PORT override lives in the listener setup, not the config loader
Read `PORT` (and only if set/non-empty) in `main.rs` where `SocketAddr` is built, overriding `config.server.port`. Config schema untouched.
- **Why**: `PORT` is a platform convention, not a config value; keeping it out of the schema avoids a second way to express the same thing (`GATEWAY_PORT` in the old k8s ConfigMap is exactly the dead-env-var bug this avoids). Minimal diff in one place.
- **Alternative considered**: config-loader-level env fallback for every field (e.g. `server.port: ${PORT}`). Rejected: implicit, spreads magic across the config layer, and collides with the `${VAR}` substitution model.

### D2: Port-override tests go in gateway-api handler tests (existing `tests.rs` convention)
Unit-level test on the address-resolution step: `PORT=9000` → 9000; unset → configured value. Plus the existing graceful-shutdown behavior gets a documenting test if not already covered. Follows repo rule: tests in separate `tests.rs` files, never inline.
- **Why**: observable contract (listen port) without needing a live socket in tests; consistent with the repo's test layout.

### D3: Instance recipe = systemd unit + docs, no installer tooling
Ship `packaging/ai-gateway.service` (User=gateway, Restart=on-failure, `StopSignal=SIGTERM` defaults, `ExecStart=/usr/local/bin/gateway-api --config /etc/ai-gateway/config.yaml`, `EnvironmentFile=/etc/ai-gateway/env`) plus a docs section: user creation, layout, key via env in `EnvironmentFile`, update = swap binary + `systemctl restart`.
- **Why**: systemd is the universal Linux instance manager; a unit file is the smallest shippable artifact. No custom installer (debian packages etc.) until demand appears — launch strategy favors lean.
- **Alternative considered**: `gateway-cli install` subcommand producing the unit. Deferred: CLI is config/ops focused; scripting the unit for now, revisit if users ask.

### D4: AWS + GCP docs are docs-site pages, with README/RUNBOOK pointers
Document the ECS/Fargate task definition (image, container port mapping, Secrets Manager env injection, `/health` health check) and the Cloud Run service (`gcloud run deploy`, `PORT` injection, `/health` health check configuration, read-only FS + `/tmp` note, SIGTERM grace). Both reference the same `${VAR}`-based key pattern. Azure Container Apps receives a "future target — same contract" note.
- **Why**: `terraform-provider` gets no AWS/GCP modules here (D-goal), so docs carry the platform story until that change exists.

### D5: Statelessness becomes a tested assertion
Add one test: with telemetry storage configured to an S3-compatible endpoint and a read-only config dir, startup and `/health` succeed — no local file creation asserted. This turns the accidental property into a regression guard.
- **Why**: it is the load-bearing serverless promise (read-only FS mounts); untested it will silently regress.

## Risks / Trade-offs

- [PORT override order surprises] → Document precedence explicitly: `PORT` env wins over config; tests pin both states.
- [Missing-env startup failure changes UX] → Already the behavior of `${VAR}` substitution; spec + test pin it; docs list required env before first run.
- [systemd unit drifts from image conventions] → Keep unit minimal and reference config path convention shared with the Docker entrypoint (`--config` default is `/app/config/default.yaml`; instance docs use `/etc/ai-gateway/config.yaml` explicitly).
- [ECS `PORT` semantics differ if containerPort is set by task mapping] → Docs instruct port mapping through `PORT`/task mapped port; the contract is the env-var override, mapping details are the operator's task-def choice (spec keeps platform words generic).
- [Cloud Run read-only FS surprises] → Docs state writable dirs explicitly (`/tmp` only); the statelessness test (D5) guards the no-write contract.
- [Real-cloud differences (ACI port injection unverified, per-platform quirks)] → Contract-level requirements are platform-neutral; per-platform validation deferred to follow-ups with no spec change needed.

## Migration Plan

1. Implement D1 (PORT override) + D2/D5 tests — pure addition, no behavior change when `PORT` unset.
2. Add `packaging/ai-gateway.service` + docs (D3), docs pages for AWS and Cloud Run (D4).
3. Update deployment docs table of contents (Docker | binary | Kubernetes | EC2/instance | ECS | Cloud Run).
4. No breaking change; rollback = revert the additive commit. No data migration (stateless).

## Open Questions

- None that change specs/approach. (Whether `gateway-cli` gains an `install` command later, and whether terraform-provider's AWS module lands before launch, are tracked separately.)