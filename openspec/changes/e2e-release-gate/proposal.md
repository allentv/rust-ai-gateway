## Why

Release health is currently unverified. The `v*` tag pipeline builds binaries and publishes a GitHub Release with no gate beyond `ci.yml`'s unit suite — and that suite has a structural blind spot: nothing constructed the production router. Three release-blocking defects were found by hand in a single session, none by CI:

1. **Router construction panic** — `build_router()` rejected `route("")` inside the MCP admin nest (axum 0.7); every passing test assembled its own mini-router, so only booting the Docker image surfaced it.
2. **Default config could never load** — `${VAR}` sequences inside YAML comments aborted startup, and `default.yaml` demanded 7 provider env vars while `.env.example` ships 2 and the docs quickstart passed 1.
3. **Documented quickstart crashed on arrival** — the `deployment.mdx` `docker run` example exited immediately; that path had never been executed.

A public showcase repo must be able to prove — automatically, before every release — that the artifact boots, serves, and works.

## What Changes

- **Boot smoke layer**: production `build_router` constructs (landed); the release binary starts with `config/default.yaml` and exactly the documented 2-env contract; `/health` and `/ui` answer; graceful shutdown.
- **Functional E2E**: chat completions (streaming + non-streaming) against the in-repo `mock-provider`, auth flow, events subscribe — with zero egress to real AI providers.
- **Container conformance**: the built image boots using the exact env contract the docs quickstart advertises; a check fails when docs, `.env.example`, and `default.yaml` drift apart.
- **Release gate**: `release.yml` job ordering so the GitHub Release and GHCR image publish only after the E2E battery is green.
- **Structure**: all planning and progress tracked in this change; archived via `openspec archive e2e-release-gate` when the battery is enforced on tags.

## Capabilities

### New Capabilities

- `e2e-release-gate`: the minimum verification battery a release candidate must pass before artifacts are published — production-router construction, boot smoke against the documented env contract, provider-free functional chat E2E, container quickstart conformance, and workflow ordering that blocks publication on failure.

### Modified Capabilities

_None._ Existing specs remain satisfied; this change adds an enforcement layer around them.

## Impact

- Workflows: `release.yml` gains an `e2e` job and `needs:` edges; `ci.yml` may host the PR-time battery. Runtime budget grows by minutes; no secrets beyond `GITHUB_TOKEN`.
- Code: new tests under `crates/gateway-api` (inline per test-conventions) plus a small conformance script; `mock-provider` reused as upstream. No production-behavior changes.
- Risk: flakiness from ports/timing must be designed out (in-process `oneshot` preferred over process spawning where possible); container boot kept to one job.
