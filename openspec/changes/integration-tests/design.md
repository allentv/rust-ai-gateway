# Design — Integration Tests

## Context

Unit tests cover individual middleware and handler logic, but nothing exercises the full axum router over HTTP — no test hits `/v1/chat/completions`, `/health`, `/v1/models`, streaming, rate limiting (429), caching, or auth (401) as a client would. The `gateway-api` crate has `src/main.rs` but no `tests/` directory. Motivation: see proposal.md — Why.

## Goals / Non-Goals

**Goals**
- Add HTTP integration tests in `crates/gateway-api/tests/` that spin up the axum router against a test `AppState`.
- Cover: non-streaming and streaming chat completions, `/health`, `/ready`, `/v1/models`, rate limiting (429), caching (hit/miss), auth (401), and error mapping.
- Use mock provider HTTP servers (via `wiremock` or `axum::test`) for deterministic responses.
- Tests are fast, isolated, and run in `cargo test --workspace`.

**Non-Goals**
- Load testing or performance benchmarks.
- End-to-end tests against real provider APIs.
- Testing config loading, CLI, or storage migration (covered by unit tests).

## Decisions

1. **Test harness in `crates/gateway-api/tests/` using `axum::test` and mock providers.**
   Each test builds a minimal `GatewayConfig` with a mock provider pointing to a local HTTP server, constructs `AppState` from it, and sends requests to the router via `axum::test`. This exercises the full middleware stack (auth → rate limit → cache → cost meter → provider call → response).

2. **Mock providers via `wiremock::MockServer`.**
   `wiremock` starts a local HTTP server with scripted responses (non-streaming JSON, streaming SSE, error responses). No external dependencies; tests are deterministic. Provider base URLs point to `http://127.0.0.1:<port>`.

3. **Test helper `build_test_app(config_path) -> Router`.**
   A shared helper in `tests/common/mod.rs` constructs the axum `Router` with all middleware from a `GatewayConfig`. Tests call this helper with different configs (no auth, rate-limited, cached, etc.).

4. **Streaming tests use `reqwest::get` or `hyper::Client` to read SSE chunks.**
   The test client reads the response body as a stream and asserts the event sequence: `data: {chunk}` events followed by `data: [DONE]`.

5. **No test framework beyond `#[tokio::test]` and `assert*` macros.**
   Keep it boring: no proptest, no fixture frameworks. Each test is self-contained with clear setup → exercise → assert.

## Risks / Trade-offs

- [Mock server port conflicts] → Use `wiremock::MockServer::start()` which picks a free port automatically.
- [Test startup time] → `wiremock` starts in ~10ms; building `AppState` is in-memory; total per-test overhead < 50ms.
- [Streaming SSE parsing in tests] → Use `bytes::Buf` to split on `\n\n` and parse `data:` lines; straightforward, no external SSE parser needed.
- [Middleware state isolation between tests] → Each test builds a fresh `AppState` and `Router`; no shared state.

## Migration Plan

1. Create `crates/gateway-api/tests/common/mod.rs` with `build_test_app` helper and mock provider setup.
2. Add test files: `chat.rs`, `health.rs`, `models.rs`, `rate_limit.rs`, `cache.rs`, `auth.rs`, `errors.rs`.
3. Each test file covers one category of behavior.
4. Rollback: delete `tests/` directory; no production code changes.

## Open Questions

None.
