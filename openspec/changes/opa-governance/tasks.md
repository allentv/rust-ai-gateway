# OPA Governance — Tasks

## 1. Config Schema

- [ ] 1.1 Add `GovernanceConfig` struct to `gateway-config/src/schema/governance.rs` with `enabled`, `engine` (enum: `builtin`, `opa`), `opa: Option<OpaConfig>`, `policies: Vec<PolicyConfig>` fields. **Verify:** `cargo test -p gateway-config` compiles and serde roundtrip tests pass.
- [ ] 1.2 Add `OpaConfig` struct with `endpoint: String`, `timeout_ms: u64` (default 5000), `fallback: FallbackStrategy` (enum: deny/allow/cached), `bundle: OpaBundleConfig`, `package: String`, `rule: String`. **Verify:** serde roundtrip test.
- [ ] 1.3 Add `OpaBundleConfig` with `enabled: bool` (default false), `url: String`, `poll_interval_secs: u64` (default 60). **Verify:** serde roundtrip test.
- [ ] 1.4 Add `FallbackStrategy` enum with deny/allow/cached variants, default deny. **Verify:** serde roundtrip test.
- [ ] 1.5 Register `GovernanceConfig` in `gateway-config/src/schema/mod.rs` and add a `governance: Option<GovernanceConfig>` field to `GatewayConfig`. **Verify:** existing config loading tests still pass; new config with `governance:` section loads correctly.
- [ ] 1.6 Add validation: if `engine` is `"opa"`, `opa` config must be present; `endpoint` must be a valid URL; `timeout_ms` must be > 0. **Verify:** validation test rejects invalid configs.

## 2. PolicyEngine Trait & Core Types

- [ ] 2.1 Create `crates/gateway-core/src/governance/mod.rs` with module root, `pub mod engine; pub mod opa;`. **Verify:** `cargo build -p gateway-core` compiles.
- [ ] 2.2 Define `PolicyInput` struct (serde::Serialize) with all fields from spec: `method`, `path`, `model`, `provider`, `messages`, `headers`, `user_id`, `team`, `virtual_key`, `metadata`, `estimated_cost`, `token_count`, `region`, `timestamp`. **Verify:** unit test serializes to expected JSON shape.
- [ ] 2.3 Define `PolicyDecision` enum: `Allow`, `Deny { reason: String, status: u16 }`, `Log { level: String }`, `Transform { transform_type: String, fields: Vec<String> }`. **Verify:** unit test.
- [ ] 2.4 Define `PolicyError` enum with thiserror: `Timeout`, `ConnectionError(String)`, `EvaluationError(String)`, `ConfigError(String)`. Map to HTTP status codes in `GatewayError` conversion. **Verify:** `cargo clippy --workspace` clean.
- [ ] 2.5 Define `PolicyEngine` trait: `async fn evaluate(&self, input: &PolicyInput) -> Result<PolicyDecision, PolicyError>`, `fn name(&self) -> &str`, `fn is_healthy(&self) -> bool`. **Verify:** trait compiles, object-safe.

## 3. OPA Client

- [ ] 3.1 Create `crates/gateway-core/src/governance/opa.rs` with `OpaClient` struct wrapping `reqwest::Client`, endpoint URL, timeout, package, rule. **Verify:** unit test constructs client from config.
- [ ] 3.2 Implement `OpaClient::evaluate(&self, input: &PolicyInput) -> Result<PolicyDecision, PolicyError>` — POST to `{endpoint}/v1/data/{package}/{rule}` with `{"input": ...}`. Handle JSON response parsing for all result shapes (bool, `{allow: bool}`, `{action: ..., reason: ...}`). **Verify:** unit test with mock HTTP server returning each result shape.
- [ ] 3.3 Implement header redaction: strip `Authorization`, `X-Api-Key`, `Cookie` values from `PolicyInput.headers` before sending to OPA. **Verify:** unit test asserts sensitive headers are `[REDACTED]`.
- [ ] 3.4 Implement timeout handling: wrap reqwest call with `tokio::time::timeout`. Return `PolicyError::Timeout` on expiry. **Verify:** unit test with delayed mock server.

## 4. OPA Engine Implementation

- [ ] 4.1 Create `OpaEngine` struct holding `OpaClient`, `FallbackStrategy`, and `moka::sync::Cache<String, PolicyDecision>` (capacity 1000, TTL 60s) for cached fallback. **Verify:** unit test constructs engine.
- [ ] 4.2 Implement `PolicyEngine` trait for `OpaEngine`: call `OpaClient::evaluate`, on success cache decision and return, on error apply fallback strategy. **Verify:** unit tests for allow/deny/transform decisions, timeout fallback (deny), timeout fallback (allow), timeout fallback (cached hit/miss).
- [ ] 4.3 Implement `is_healthy()` — returns true if last evaluation succeeded within last 60s or no evaluations attempted yet. **Verify:** unit test.

## 5. Governance Middleware Integration

- [ ] 5.1 Create `GovernanceMiddleware` struct in `gateway-core/src/governance/mod.rs` holding `Box<dyn PolicyEngine>`. Implement `tower::Layer` and `tower::Service` that calls `engine.evaluate()` before forwarding to inner service. **Verify:** unit test constructs middleware with mock engine.
- [ ] 5.2 Add tracing span around OPA evaluation: `info_span!("opa_evaluate", endpoint, package, rule, decision, latency_ms)`. **Verify:** `cargo clippy --workspace` clean; tracing output visible in integration test.
- [ ] 5.3 Add Prometheus metrics: `gateway_opa_evaluations_total` (counter by decision, fallback), `gateway_opa_evaluations_duration_seconds` (histogram), `gateway_opa_errors_total` (counter by error type), `gateway_opa_fallback_total` (counter by strategy). **Verify:** unit test increments counters.
- [ ] 5.4 Extend governance audit log entries with `engine: String` and `fallback: bool` fields. **Verify:** audit log entry includes engine field.

## 6. Config Wiring & Startup

- [ ] 6.1 In `gateway-core/src/config.rs` (or `gateway-api/src/main.rs`), resolve `GovernanceConfig.engine` to a `Box<dyn PolicyEngine>` at startup: `"builtin"` → stub builtin engine, `"opa"` → `OpaEngine::new(config.opa)`. **Verify:** gateway starts with `engine: builtin` and `engine: opa` configs.
- [ ] 6.2 Wire `GovernanceMiddleware` into the axum router pipeline (after auth, before cache/provider). **Verify:** `cargo build -p gateway-api` compiles; gateway starts and `/health` returns 200.

## 7. Health Endpoint

- [ ] 7.1 Add `GET /v1/governance/opa/health` handler returning `{"engine": "opa", "connected": bool, "last_eval_at": Option<String>, "last_error": Option<String>, "latency_ms": Option<u64>}`. **Verify:** curl returns correct JSON when OPA is running and when it's down.
- [ ] 7.2 Health endpoint MUST NOT block if OPA is unreachable — return 200 with `connected: false`. **Verify:** unit test with unreachable endpoint returns 200.

## 8. Bundle Hot-Reload

- [ ] 8.1 Implement `BundlePoller` in `gateway-core/src/governance/opa.rs` — background tokio task that polls `bundle.url` at `poll_interval_secs` with ETag/If-None-Match. **Verify:** unit test with mock HTTP server; polls, doesn't re-download on 304.
- [ ] 8.2 Bundle download failure MUST log error and continue with previous bundle. **Verify:** unit test: mock server returns 500, poller logs error, engine continues evaluating.

## 9. Tests

- [ ] 9.1 Integration test: start gateway with `engine: opa`, mock OPA server returns allow → request succeeds. **Verify:** `cargo test -p gateway-core` passes.
- [ ] 9.2 Integration test: mock OPA server returns deny → gateway returns 403. **Verify:** test passes.
- [ ] 9.3 Integration test: mock OPA server times out → fallback deny returns 503. **Verify:** test passes.
- [ ] 9.4 Integration test: OPA server down, fallback cached → second request uses cached decision. **Verify:** test passes.
- [ ] 9.5 Config validation test: `engine: opa` without `opa:` section → startup error. **Verify:** test passes.
- [ ] 9.6 Config validation test: invalid endpoint URL → startup error. **Verify:** test passes.

## 10. MCP/A2A Tool Governance via OPA

- [ ] 10.1 Add `McpOpaConfig` struct to `gateway-config/src/schema/governance.rs` with `enabled: bool`, `package: String`, `rule: String`. Wire into `GovernanceConfig.mcp.opa`. **Verify:** serde roundtrip test.
- [ ] 10.2 Add `A2aOpaConfig` struct with same fields. Wire into `GovernanceConfig.a2a.opa`. **Verify:** serde roundtrip test.
- [ ] 10.3 Implement `McpToolGovernance` in `gateway-core/src/mcp/governance.rs` — evaluate config rules first (in-memory), short-circuit on deny; if allow/no-match, call OPA via `OpaClient`. **Verify:** unit tests for config-deny-short-circuit, config-allow-opa-allow, config-allow-opa-deny, no-config-opa-allow, no-config-opa-deny.
- [ ] 10.4 Implement `A2aAgentGovernance` in `gateway-core/src/a2a/governance.rs` — same pattern as MCP: config first, then OPA. **Verify:** unit tests for all scenarios.
- [ ] 10.5 Add MCP governance OPA input serialization: `McpGovernanceInput` struct with `action`, `tool_name`, `tool_arguments`, `virtual_key`, `team`, `user_id`, `metadata`, `timestamp`. **Verify:** JSON serialization test.
- [ ] 10.6 Add A2A governance OPA input serialization: `A2aGovernanceInput` struct with `action`, `agent_id`, `agent_url`, `virtual_key`, `team`, `user_id`, `metadata`, `timestamp`. **Verify:** JSON serialization test.
- [ ] 10.7 Wire MCP governance into MCP tool invocation path — evaluate before `tools/call`. **Verify:** integration test with mock OPA: tool allowed, tool denied by config, tool denied by OPA.
- [ ] 10.8 Wire A2A governance into A2A agent invocation path — evaluate before agent call. **Verify:** integration test with mock OPA: agent allowed, agent denied by config, agent denied by OPA.
- [ ] 10.9 Add Prometheus metrics for MCP/A2A governance: `gateway_mcp_governance_evaluations_total` and `gateway_a2a_governance_evaluations_total` by decision and engine. **Verify:** metric increment test.

## 11. Documentation & Cleanup

- [ ] 11.1 Update `openspec/specs/governance/spec.md` to reference OPA as an available engine backend. **Verify:** spec file updated.
- [ ] 11.2 Add example OPA Rego policies in `examples/opa-policies/` — model allowlist, PII detection, MCP tool governance, A2A agent governance. **Verify:** examples load in OPA without errors.
- [ ] 11.3 Run `mise run check` (lint + fmt + test) — all pass. **Verify:** CI-green command.
