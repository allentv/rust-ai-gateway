# Design — e2e-release-gate

Derived from the E2EExplorer investigation (evidence: run 46250278981, `grep` over
`CARGO_BIN_EXE`/`assert_cmd`/`oneshot`, `release.yml`/`ci.yml`/`Dockerfile` reads).
Requirements live in `specs/e2e-release-gate/spec.md`; this file records *how*.

## Gap summary

~910 tests, all green, but every handler test drives a **mini-router** and pins
`base_url` to the real OpenAI with vacuous status assertions
(`200 || 400 || 502`). Nothing starts the binary, loads `config/default.yaml`
through `load_config_with_env`, resolves `${VAR}`, exercises SIGTERM, or sends
one chat request through the complete middleware stack to a localhost upstream.
The container/quickstart env contract and the release job ordering are
unchecked. Existing `tests/e2e/run.sh` validates the *observability stack* —
right precedent for case layout, wrong target.

## Harness decisions

| Layer | Choice | Why |
|---|---|---|
| Functional E2E | **In-process `tower::ServiceExt::oneshot` against `build_router`** | existing idiom, sub-second, no ports/processes, immune to nextest parallelism; rides the current `Test` job |
| Upstream | **`mock-provider` promoted to lib target** (`build_app(MockConfig) -> Router`) + `gateway-api` dev-dependency; binds `127.0.0.1:0`, port written into fixture config | real HTTP upstream, zero fixed ports, no egress |
| Boot smoke | **cargo integration test** `crates/gateway-api/tests/boot_smoke.rs` using `env!("CARGO_BIN_EXE_gateway-api")` | only place binaries are buildable; spawn with `Command::envs` (never `set_var`), poll-with-deadline, SIGTERM → exit 0 |
| Container | **plain `docker build`/`run` in a workflow job** (new `e2e.yml`), amd64, buildx `type=gha` cache | the image contract can't be tested in-process; testcontainers rejected (would make every `cargo test` need a Docker daemon) |
| Glue asserts | keep `tests/e2e/cases/*.sh` for container curls | existing convention |

## CI wiring

- `ci.yml`: unchanged; `Test` picks up inline functional cases + `boot_smoke`
  for free (+10–30 s). Add `scripts/check-env-contract.sh` to `Conventions`.
- new `e2e.yml`: container layer on `main` pushes + PRs touching
  `Dockerfile*`, `config/**`, `deployment.mdx`, `getting-started.mdx`
  (2–4 min cached, 8–10 min cold) — Rust-only PRs don't pay the Docker build.
- `release.yml`: new `e2e` job (boot smoke on the built linux-amd64 artifact +
  container quickstart + env-contract check); `github-release` and `docker`
  become `needs: [build-binary, e2e]`. E2E failure ⇒ no release, no GHCR tags.
  No secrets beyond default `GITHUB_TOKEN`.

## Hermeticity rules (from the investigation)

1. Mock and gateway bind port 0 or a probe-selected free port; never 8080/8081.
2. Every fixture `base_url` → localhost; **never assert `/ready` 200 against
   default config** (it actively probes api.openai.com / api.anthropic.com,
   `readiness.rs:31-60`) — assert "responds" there, 200 only with the mock.
3. Poll with deadlines (10 s / 100 ms), no sleeps; set `MOCK_TOKEN_DELAY_US`.
4. Login limiter is a process-global 5/60s (`auth.rs:29-45`) — ≤5 login
   attempts per test binary.
5. Always set a temp `storage.database_path` (default `gateway.db` persists
   and skips admin bootstrap on the second run).
6. `/ui` asserts require `pnpm build` first (debug serves `dist/` from disk;
   CI already builds it).

## Known release defect the gate must catch (and we fix at once)

`release.yml`'s `build-binary` never runs the UI build and `Dockerfile` has no
Node stage, while `crates/gateway-api/src/ui/dist/` is gitignored — so
CI-built release binaries and the published GHCR image would embed **no UI**
and serve `/ui` → 404 (rust-embed tolerates a missing folder; `serve_path`
404s), while local builds serve 200. Fix: pnpm UI build step in
`build-binary`, Node stage in `Dockerfile`. Boot-smoke case 2 (`/ui` 200)
locks the contract.

## First test cases (spec mapping)

1. `build_router_constructs_and_routes` — landed (spec: router construction).
2. `boot_smoke_default_config_healthy` — spawn with the 2-env contract;
   `/health` 200 + `/ui` 200 ≤10 s; SIGTERM → exit 0.
3. `boot_fails_fast_missing_env` — non-zero exit, stderr names the variable.
4. `chat_non_streaming_roundtrip` — 200, content from mock,
   `usage.total_tokens > 0`, `finish_reason == "stop"`.
5. `chat_streaming_sse_framing` — `text/event-stream`, ≥1 `data:` line,
   terminal `[DONE]`, usage chunk.
6. `auth_flow_login_and_key` — bootstrapped admin login → JWT → key create 201;
   unauthenticated 401.
7. `provider_rate_limit_429` — `requests_per_minute: 1` → 429 + `Retry-After`.
8. `cache_hit_served` — second identical chat does not re-hit upstream
   (mock exposes `request_count`).
9. `events_subscribe_and_deliver` — subscribe → chat → event observed → delete.
10. `container_quickstart_contract` + `scripts/check-env-contract.sh` —
    literal `deployment.mdx` command boots; required vars ⊆ `.env.example`
    ⊆ quickstart `-e` set.

## Phasing

- **Phase 1 (hours):** boot smoke + env-contract script + `release.yml` gate
  edges (+ the `/ui` build fix above). Prove on the first pre-release tag with
  a deliberate failure (tasks 5.2): no release may appear.
- **Phase 2 (1–2 days):** mock-provider lib target, cases 4–9 inline.
- **Phase 3 (2–3 days):** `e2e.yml` container conformance.
- **Phase 4 (optional):** compose stack, CLI battery, runtime budget record
  (task 5.3), then `openspec archive e2e-release-gate`.
