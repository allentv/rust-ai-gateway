## Purpose

Defines the minimum verification battery a release candidate must pass before artifacts are published: production-router construction, boot smoke against the documented env contract, provider-free functional chat E2E, container quickstart conformance, and the workflow gate that enforces all of it.

## ADDED Requirements

### Requirement: Production router construction test
- The workspace MUST contain a test that constructs the production `build_router` router — the same path `main.rs` uses — so router-assembly failures break CI instead of release boot.
- The test MUST assert `GET /health` returns 200 through the full middleware stack and that nested routes (e.g. `POST /v1/mcp/servers`) are reachable (non-404).

#### Scenario: Router assembly regression caught pre-merge
- **WHEN** a change introduces an invalid axum route path or conflicting registration
- **THEN** CI fails in the construction test rather than at release-image boot

### Requirement: Boot smoke test
- A release candidate MUST prove the built server binary starts with `config/default.yaml` and exactly the env vars documented in `.env.example` (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`).
- The smoke MUST verify `GET /health` → 200, `GET /ui` → 200, and graceful shutdown on SIGTERM (exit code 0).

#### Scenario: Default config boots with the documented env contract
- **WHEN** the binary is started with the default config and the two documented env vars
- **THEN** it serves `/health` 200 without startup panic or env-resolution abort

#### Scenario: Missing env var fails fast with a clear error
- **WHEN** a required env var is absent
- **THEN** startup exits non-zero naming the missing variable (documented contract, not a crash)

### Requirement: Functional chat E2E without real providers
- An E2E suite MUST exercise `POST /v1/chat/completions` — streaming and non-streaming — against the in-repo `mock-provider`, asserting response content, non-zero `usage`, and SSE framing (`data:` chunks terminated by `[DONE]`).
- E2E tests MUST NOT perform network egress to real AI providers; provider `base_url` in test configs MUST point at localhost/mock.

#### Scenario: Chat round-trip against the mock upstream
- **WHEN** the suite sends a chat completion routed at mock-provider
- **THEN** a well-formed 200 response with token usage returns and zero external egress occurs

#### Scenario: Streaming framing is well-formed
- **WHEN** `stream: true` is requested
- **THEN** the SSE stream contains `data:` events and a terminal `[DONE]`

### Requirement: Container quickstart conformance
- The published container image MUST boot using the exact environment contract documented in the docs-site quickstart.
- An automated check MUST fail when the quickstart's env vars, `.env.example`, and the vars `default.yaml` requires diverge.

#### Scenario: Docs quickstart stays executable
- **WHEN** `deployment.mdx` quickstart env vars or `default.yaml` required vars change
- **THEN** the conformance check fails until docs, `.env.example`, and config agree

### Requirement: Release gate ordering
- The `release.yml` workflow MUST NOT publish the GitHub Release or push the GHCR image until every E2E job completes successfully.
- On E2E failure, no release artifacts are published.

#### Scenario: Failed E2E blocks publication
- **WHEN** an E2E job fails during a `v*` tag build
- **THEN** the release-publishing jobs are skipped and no GitHub Release or GHCR image appears

#### Scenario: Green battery publishes
- **WHEN** every E2E job passes on a `v*` tag
- **THEN** binaries, release notes, and the multi-arch image publish as today
