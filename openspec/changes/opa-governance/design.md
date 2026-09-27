## Context

The governance spec defines a policy engine with built-in rule types. No policy engine trait or abstraction exists yet — governance is entirely unimplemented. This change introduces OPA as the first external policy engine backend, requiring us to design the pluggable engine abstraction from scratch.

Key constraints:
- Tech stack: Rust 2021, tokio, reqwest, serde, axum, tracing
- OPA exposes a REST API at `POST /v1/data/{package}/{rule}` returning JSON results
- Must not break existing config (governance section doesn't exist yet, so no backward compat risk)
- Must be opt-in: builtin engine is the default
- OPA is an external dependency — network calls must be timeout-protected and cancellation-safe

## Goals / Non-Goals

**Goals:**
- Define a `PolicyEngine` trait in `gateway-core` that both builtin and OPA engines implement
- OPA client that evaluates Rego policies via HTTP with proper error handling and timeouts
- Config schema (`OpaConfig`) in `gateway-config` for OPA connection, fallback, and bundle settings
- Fallback strategy (deny/allow/cached) when OPA is unreachable
- Observability: tracing spans, Prometheus metrics, governance audit log entries tagged with engine type
- Health check endpoint for OPA connectivity

**Non-Goals:**
- Implementing the builtin policy engine (separate change)
- OPA bundle management UI (future web-ui work)
- OPA Wasm bundle evaluation (use REST API only)
- Rego policy authoring tools or validation (OPA's responsibility)
- A2A/MCP tool governance via OPA (those use separate governance configs)

## Decisions

### 1. `PolicyEngine` trait in `gateway-core`

Define a trait that abstracts policy evaluation, allowing both builtin and OPA backends:

```rust
#[async_trait]
pub trait PolicyEngine: Send + Sync {
    async fn evaluate(&self, input: PolicyInput) -> Result<PolicyDecision, PolicyError>;
    fn name(&self) -> &str;
    fn is_healthy(&self) -> bool;
}
```

- `PolicyInput` is a serializable struct carrying all request context fields.
- `PolicyDecision` is an enum: `Allow`, `Deny { reason, status }`, `Log { level }`, `Transform { ... }`.
- `OpaEngine` implements this trait by POSTing to OPA and interpreting results.
- The governance middleware holds a `Box<dyn PolicyEngine>` resolved at startup.

**Rationale**: Trait-based dispatch is idiomatic Rust, avoids enum-based engine switching, and makes adding future engines (Cedar, etc.) trivial.

### 2. OPA HTTP client via reqwest

Use the existing `reqwest` dependency (already in workspace) for OPA HTTP calls.

- `OpaClient` wraps `reqwest::Client` with the configured endpoint and timeout.
- Evaluation: `POST {endpoint}/v1/data/{package}/{rule}` with `{"input": { ... }}`.
- Response parsing: handle `{"result": true}`, `{"result": false}`, and `{"result": {"action": ..., ...}}` shapes.
- Timeouts: per-request timeout from config (`timeout_ms`), separate from reqwest client timeout.
- Connection pooling: reuse reqwest's built-in connection pool.

**Rationale**: reqwest is already a dependency, handles connection pooling and TLS, and is well-tested. No new dependency needed.

### 3. Fallback: deny by default

When OPA is unreachable:
- `"deny"` (default) — return 503, log as fallback.
- `"allow"` — forward request, log as fallback.
- `"cached"` — use in-memory LRU cache of recent decisions (keyed by SHA-256 of serialized input).

The cache uses `moka::sync::Cache` (already a workspace dependency via the cache layer) with TTL 60s and capacity 1000.

**Rationale**: Deny-by-default is the secure posture. Cached fallback provides resilience without sacrificing security for previously-evaluated requests.

### 4. Bundle polling as optional feature

Bundle support is opt-in via `bundle.enabled`. When enabled:
- Background tokio task polls the bundle URL at `poll_interval_secs`.
- Uses ETag/If-None-Match to avoid re-downloading unchanged bundles.
- On download, logs the event; OPA auto-reloads from its bundle source.
- The gateway does NOT manage OPA's bundle store — it only triggers re-evaluation.

**Rationale**: Most OPA deployments manage bundles via OPA's own bundle mechanism. The gateway's role is to detect when policies change and ensure OPA has the latest. Keeping this simple avoids duplicating OPA's bundle management.

### 5. Config schema location

Add `OpaConfig` to `gateway-config/src/schema/core.rs` (alongside server/provider config) or a new `governance.rs` file. Given governance is a significant new section, a dedicated `governance.rs` is cleaner.

**Rationale**: Governance config is its own domain. Splitting it out keeps `core.rs` focused and follows the pattern of `mcp.rs`, `auth.rs`, `observability.rs`.

### 6. Observability via existing infrastructure

- Tracing: use `tracing::info_span!` / `tracing::instrument` (already used throughout).
- Prometheus: use `prometheus` crate (already in workspace) for counters and histograms.
- Audit logging: extend the existing audit log struct with an `engine` field.

**Rationale**: No new observability dependencies. Consistent with existing patterns.

### 7. Layered tool/agent governance (config → OPA)

MCP tool governance and A2A agent governance use a two-phase evaluation:
1. **Config rules first** (in-memory, <1ms) — per-key/team allow/deny lists from `McpGovernanceConfig` / A2A equivalent
2. **OPA second** (network call, configurable timeout) — only called if config rules allow (or no match)

This is AND logic: both config AND OPA must allow. Config deny short-circuits (no OPA call). Rationale:
- Config rules are the fast path for simple allow/deny — no network overhead
- OPA provides the advanced policy layer (complex conditions, external data, team-level Rego policies)
- Config rules serve as a safety net even if OPA is misconfigured
- Users who don't need OPA keep using config-only (zero overhead)

Config is NOT ignored when OPA is enabled — they compose. This is a deliberate departure from the chat governance model where OPA replaces the builtin engine entirely, because tool/agent governance has a simpler rule structure that config handles well.

## Risks / Trade-offs

| Risk | Mitigation |
|---|---|
| OPA latency adds to request latency | Timeout (configurable, default 5s) + fallback; OPA is typically <10ms for simple policies |
| OPA unreachable in production | Fallback strategy + health check + Prometheus alerting on `gateway_opa_errors_total` |
| Input serialization large (full messages) | Messages already in memory for the request; serialization is O(n) in message count, bounded by token limits |
| Bundle polling adds network traffic | ETag-based polling; only downloads when changed; configurable interval |
| Rego policy bugs cause unexpected denials | Fallback to cached decisions; dry-run mode in governance spec allows testing without enforcement |
| Config + OPA interaction confusing | Clear docs: config deny = hard stop, config allow = OPA evaluates; both must allow. Config is safety net, OPA is policy engine |
| New dependency (none) | reqwest and moka already in workspace; OPA is an external service, not a Rust dependency |
