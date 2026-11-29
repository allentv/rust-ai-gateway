## 1. Production Router Coverage

- [x] 1.1 Add `build_router_constructs_and_routes` regression test in `router.rs` (construction, `/health` 200 through the real stack, nested `POST /v1/mcp/servers` non-404); verified green: 112 gateway-api tests, clippy `-D warnings`, fmt
- [x] 1.2 Fix the underlying panic (`route("")` → `route("/")`) and verify the real binary boots: `/health` 200, `/ui` 200, MCP admin 401, graceful shutdown

## 2. Boot Smoke

- [ ] 2.1 Add a boot-smoke test/harness: start `gateway-api --config config/default.yaml` with exactly `OPENAI_API_KEY` + `ANTHROPIC_API_KEY`, poll `/health` and `/ui`, SIGTERM for graceful shutdown, assert exit 0; verify locally first
- [ ] 2.2 Wire the smoke into CI against the release-profile binary (reuse the `release.yml` build artifact or build once per run)

## 3. Functional E2E vs mock-provider

- [ ] 3.1 Stand up `mock-provider` for tests (in-process or in-job) and a test config whose provider `base_url` is pinned to localhost — assert no egress beyond it
- [ ] 3.2 Non-streaming chat round-trip: 200, response content, non-zero `usage`
- [ ] 3.3 Streaming chat: SSE `data:` framing + terminal `[DONE]`
- [ ] 3.4 Auth flow: login → API key create → authenticated request succeeds; unauthenticated request 401
- [ ] 3.5 Events: subscribe → publish → delivery observed

## 4. Container Conformance

- [ ] 4.1 Boot the built image with exactly the `deployment.mdx` quickstart env vars; assert `/health` 200 (regression for the hand-found crash)
- [ ] 4.2 Env-contract check: every var required by `default.yaml` is documented in `.env.example` AND the quickstart; fails on drift

## 5. Release Gate

- [ ] 5.1 Add the E2E job to `release.yml` and set `github-release` + `docker` to `needs: [build-binary, e2e]` so publication is blocked on failure
- [ ] 5.2 Dry-run on a pre-release tag: introduce a deliberate E2E failure, confirm no release publishes, revert
- [ ] 5.3 Record end-to-end tag-pipeline runtime; keep the battery inside the workflow's practical budget

## 6. Validation & Archive

- [ ] 6.1 Full battery green on `main` for one full cycle (CI + E2E + docs)
- [ ] 6.2 `openspec archive e2e-release-gate` with a summary of what the gate now catches
