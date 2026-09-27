## Purpose

Provide an optional OPA (Open Policy Agent) integration for the governance policy engine. **OPA is entirely optional** — the built-in config-based engine is the default and primary approach for all governance use cases. OPA is for teams that need externalized, Rego-based policy management at scale (enterprise, multi-team, compliance-heavy environments). Config-based governance is always available, always fast (in-memory), and requires no external dependencies.

---

## ADDED Requirements

### Requirement: OPA Client Configuration

- OPA integration is OPTIONAL. When `governance.engine` is omitted or `"builtin"`, the gateway uses only config-based governance — no OPA dependency, no network calls.
- When enabled (`engine: "opa"`), the gateway MUST support configuring an OPA server endpoint for policy evaluation.
- Configuration MUST include: `endpoint` (URL), `timeout` (default 5s), `fallback` strategy, and optional `bundle` polling settings.
- The `endpoint` MUST support both direct HTTP connections and Unix socket connections.
- Configuration MUST be validatable at startup (connection test is optional, not required).

```yaml
governance:
  engine: "opa"  # or "builtin" (default)

  opa:
    endpoint: "http://localhost:8181"
    timeout_ms: 5000
    fallback: "deny"  # "deny" | "allow" | "cached"
    bundle:
      enabled: false
      url: ""
      poll_interval_secs: 60
      resource: "/v1/data/gateway/authz"
```

#### Scenario: OPA endpoint configured
- **WHEN** `governance.engine` is `"opa"` and `governance.opa.endpoint` is set
- **THEN** the gateway sends policy evaluation requests to the configured OPA endpoint

#### Scenario: Builtin engine default
- **WHEN** `governance.engine` is omitted or `"builtin"`
- **THEN** the gateway uses the built-in policy engine (no OPA calls)

#### Scenario: Invalid endpoint at startup
- **WHEN** the OPA endpoint URL is malformed
- **THEN** the gateway rejects the configuration at startup with a validation error

### Requirement: OPA Policy Evaluation

- The gateway MUST evaluate OPA policies by sending POST requests to `POST {endpoint}/v1/data/{package}/{rule}`.
- The request body MUST contain an `input` object with the full request context serialized as JSON.
- The `input` object MUST include: `method`, `path`, `model`, `provider`, `messages`, `headers`, `user_id`, `team`, `virtual_key`, `metadata`, `estimated_cost`, `token_count`, `region`, `timestamp`.
- The gateway MUST interpret the OPA response's `result` field as a policy decision.
- A result of `true` or `{"allow": true}` MUST be interpreted as `allow`.
- A result of `false` or `{"allow": false}` MUST be interpreted as `deny`.
- A result with `{"action": "deny", "reason": "..."}` MUST be interpreted as `deny` with the provided reason.
- A result with `{"action": "log", "level": "warn"}` MUST be interpreted as `log`.
- A result with `{"action": "transform", "type": "redact", ...}` MUST be interpreted as `transform`.

#### Scenario: OPA allows request
- **WHEN** the OPA evaluation returns `{"result": true}`
- **THEN** the gateway forwards the request to the provider

#### Scenario: OPA denies request
- **WHEN** the OPA evaluation returns `{"result": false}`
- **THEN** the gateway returns 403 Forbidden with the OPA-provided reason (or a default message)

#### Scenario: OPA returns structured decision
- **WHEN** the OPA evaluation returns `{"result": {"action": "deny", "reason": "model not approved"}}`
- **THEN** the gateway denies the request with status 403 and message "model not approved"

#### Scenario: OPA returns transform action
- **WHEN** the OPA evaluation returns `{"result": {"action": "transform", "type": "redact", "fields": ["messages"]}}`
- **THEN** the gateway applies the transform to the specified fields before forwarding

### Requirement: OPA Input Context

- The gateway MUST serialize the full request context as the `input` field for OPA evaluation.
- The input MUST be a JSON object with the following fields:
  - `method` — HTTP method (always `"POST"` for chat completions)
  - `path` — request path (e.g., `/v1/chat/completions`)
  - `model` — requested model name
  - `provider` — requested or resolved provider name
  - `messages` — array of message objects (role, content)
  - `headers` — request headers (redacted for security)
  - `user_id` — authenticated user ID (if available)
  - `team` — team assignment (if available)
  - `virtual_key` — virtual key used (if available)
  - `metadata` — key metadata key-value pairs
  - `estimated_cost` — estimated cost in USD
  - `token_count` — estimated input token count
  - `region` — request origin region (if resolvable)
  - `timestamp` — ISO 8601 timestamp of the request
- Sensitive header values (Authorization, API keys) MUST be redacted before sending to OPA.

#### Scenario: Full context sent to OPA
- **WHEN** a request with model "gpt-4", team "engineering", and estimated cost $0.50 is evaluated
- **THEN** the OPA input contains all listed fields with correct values

#### Scenario: Headers redacted
- **WHEN** the request includes an `Authorization` header
- **THEN** the header value is replaced with `[REDACTED]` in the OPA input

#### Scenario: Optional fields omitted
- **WHEN** a request has no `user_id` or `team`
- **THEN** those fields are `null` or omitted from the OPA input

### Requirement: OPA Fallback Strategy

- When OPA is unreachable or returns an error, the gateway MUST apply the configured fallback strategy.
- `fallback: "deny"` — deny all requests (secure default).
- `fallback: "allow"` — allow all requests (permissive, use with caution).
- `fallback: "cached"` — use the last-known decision for the same input hash (requires in-memory cache of recent decisions).
- Fallback decisions MUST be logged with `fallback: true` and the reason (timeout, connection error, etc.).
- The fallback cache (when `cached` is selected) MUST hold at minimum 1000 recent decisions with a TTL of 60 seconds.

#### Scenario: OPA timeout triggers fallback
- **WHEN** the OPA evaluation times out and `fallback` is `"deny"`
- **THEN** the request is denied with a 503 Service Unavailable and logged as a fallback decision

#### Scenario: OPA connection refused triggers fallback
- **WHEN** the OPA endpoint is unreachable and `fallback` is `"allow"`
- **THEN** the request is forwarded to the provider and logged as a fallback decision

#### Scenario: Cached fallback used
- **WHEN** OPA is unreachable and `fallback` is `"cached"` and a previous decision for this input exists
- **THEN** the cached decision is applied and logged as a fallback decision

#### Scenario: Cached fallback misses
- **WHEN** OPA is unreachable and `fallback` is `"cached"` and no previous decision exists
- **THEN** the request is denied with a 503 (safe default)

### Requirement: OPA Bundle Hot-Reload

- The gateway MUST support downloading OPA policy bundles via REST.
- When `bundle.enabled` is true, the gateway MUST poll the bundle URL at `poll_interval_secs` intervals.
- On successful download, the gateway MUST notify OPA to reload policies (via `POST /v1/bundles/{name}` or re-evaluation).
- Bundle download failures MUST be logged but MUST NOT disrupt active policy evaluation (OPA continues with last-loaded policies).
- Bundle download MUST support ETag/If-None-Match for efficient polling.

#### Scenario: Bundle loaded on startup
- **WHEN** `bundle.enabled` is true and the gateway starts
- **THEN** the gateway downloads the bundle before accepting policy evaluation requests

#### Scenario: Bundle refreshed periodically
- **WHEN** the poll interval elapses
- **THEN** the gateway checks for bundle updates via ETag comparison

#### Scenario: Bundle download fails
- **WHEN** a bundle download fails (network error, 4xx, 5xx)
- **THEN** the gateway logs the error and continues with the previously loaded bundle

### Requirement: OPA Observability

- The gateway MUST emit tracing spans for each OPA evaluation call.
- The span MUST include: `opa.endpoint`, `opa.package`, `opa.rule`, `opa.decision`, `opa.latency_ms`.
- The gateway MUST track the following Prometheus metrics:
  - `gateway_opa_evaluations_total` — counter by decision (allow/deny/error) and fallback (true/false).
  - `gateway_opa_evaluations_duration_seconds` — histogram of evaluation latency.
  - `gateway_opa_errors_total` — counter by error type (timeout, connection_error, parse_error).
  - `gateway_opa_fallback_total` — counter by fallback strategy used.
- The governance audit log MUST include an `engine: "opa"` field when OPA is the evaluation backend.

#### Scenario: Tracing span emitted
- **WHEN** an OPA evaluation is performed
- **THEN** a tracing span is created with the listed fields

#### Scenario: Prometheus metrics updated
- **WHEN** an OPA evaluation completes
- **THEN** the `gateway_opa_evaluations_total` and `gateway_opa_evaluations_duration_seconds` metrics are updated

#### Scenario: Fallback logged
- **WHEN** a fallback decision is made
- **THEN** the `gateway_opa_fallback_total` metric is incremented and the governance audit log entry includes `fallback: true`

### Requirement: OPA Health Check

- The gateway MUST expose an OPA connection health status at the existing `/v1/providers/health` endpoint (or a new `/v1/governance/opa/health` endpoint).
- The health check MUST report: `connected` (bool), `last_eval_at` (timestamp), `last_error` (string or null), `latency_ms` (last evaluation latency).
- The health check MUST NOT block if OPA is unreachable (return degraded status, not error).

#### Scenario: OPA healthy
- **WHEN** the OPA endpoint is reachable and responding
- **THEN** the health check returns `connected: true` with current latency

#### Scenario: OPA unreachable
- **WHEN** the OPA endpoint is unreachable
- **THEN** the health check returns `connected: false` with the last error message

#### Scenario: OPA health does not block gateway
- **WHEN** the health check is called while OPA is unreachable
- **THEN** the gateway returns a degraded health status (HTTP 200 with `connected: false`), not an error

### Requirement: MCP Tool Governance via OPA

- OPA tool governance is OPTIONAL. Config-based rules (`McpGovernanceConfig` per-key/team allow/deny lists) are the PRIMARY and DEFAULT mechanism — they work without OPA and require no external dependencies.
- When `governance.mcp.opa.enabled` is `true`, the gateway MUST evaluate tool governance decisions via OPA in ADDITION to config-based rules. Config is never bypassed.
- Config-based rules MUST be evaluated FIRST (in-memory, fast). If config denies, the request is denied immediately — OPA is NOT called (short-circuit).
- If config rules allow (or no matching rule exists), the gateway MAY send the tool context to OPA for a second evaluation.
- OPA is additive: both config AND OPA must allow for the tool invocation to proceed.
- The OPA input for tool governance MUST include: `action` (`"tool_call"`), `tool_name`, `tool_arguments`, `virtual_key`, `team`, `user_id`, `metadata`, `timestamp`.
- The OPA package for tool governance MUST be configurable separately (e.g., `governance.mcp.opa_package`).
- Fallback behavior MUST follow the same strategy as chat governance (`governance.opa.fallback`).

```yaml
governance:
  engine: "opa"
  opa:
    endpoint: "http://localhost:8181"
    fallback: "deny"
  mcp:
    opa:
      enabled: true
      package: "gateway.mcp.authz"
      rule: "allow"
```

#### Scenario: Config denies, OPA not called
- **WHEN** `McpGovernanceConfig` denies tool "exec_command" for virtual key "vk_123"
- **THEN** the gateway returns 403 immediately without calling OPA

#### Scenario: Config allows, OPA allows
- **WHEN** config rules allow tool "web_search" for the key, and OPA returns `{"result": {"allow": true}}`
- **THEN** the gateway invokes the tool

#### Scenario: Config allows, OPA denies
- **WHEN** config rules allow tool "web_search" for the key, but OPA returns `{"result": {"allow": false, "reason": "tool blocked by policy"}}`
- **THEN** the gateway returns 403 with "tool blocked by policy"

#### Scenario: No config rule, OPA allows
- **WHEN** no config rule matches the key/team, and OPA returns `{"result": {"allow": true}}`
- **THEN** the gateway invokes the tool

#### Scenario: No config rule, OPA denies
- **WHEN** no config rule matches the key/team, and OPA returns `{"result": {"allow": false}}`
- **THEN** the gateway returns 403

#### Scenario: Tool governance fallback
- **WHEN** OPA is unreachable during tool governance and fallback is `"deny"`
- **THEN** the tool invocation is denied with 503

### Requirement: A2A Agent Governance via OPA

- OPA agent governance is OPTIONAL. Config-based rules (per-key/team allow/deny lists) are the PRIMARY and DEFAULT mechanism — they work without OPA and require no external dependencies.
- When `governance.a2a.opa.enabled` is `true`, the gateway MUST evaluate agent governance decisions via OPA in ADDITION to config-based rules. Config is never bypassed.
- Config-based rules MUST be evaluated FIRST. If config denies, the request is denied immediately — OPA is NOT called.
- If config rules allow (or no matching rule exists), the gateway MAY send the agent context to OPA for a second evaluation.
- OPA is additive: both config AND OPA must allow for the agent invocation to proceed.
- The OPA input for agent governance MUST include: `action` (`"agent_call"`), `agent_id`, `agent_url`, `virtual_key`, `team`, `user_id`, `metadata`, `timestamp`.
- The OPA package for agent governance MUST be configurable separately (e.g., `governance.a2a.opa_package`).
- Fallback behavior MUST follow the same strategy as chat governance (`governance.opa.fallback`).

```yaml
governance:
  engine: "opa"
  a2a:
    opa:
      enabled: true
      package: "gateway.a2a.authz"
      rule: "allow"
```

#### Scenario: Config denies, OPA not called
- **WHEN** config rules deny agent "code-executor" for virtual key "vk_123"
- **THEN** the gateway returns 403 immediately without calling OPA

#### Scenario: Config allows, OPA allows
- **WHEN** config rules allow agent "research-agent" for the key, and OPA returns `{"result": {"allow": true}}`
- **THEN** the gateway invokes the agent

#### Scenario: Config allows, OPA denies
- **WHEN** config rules allow agent "research-agent", but OPA returns `{"result": {"allow": false, "reason": "agent blocked by policy"}}`
- **THEN** the gateway returns 403 with "agent blocked by policy"

#### Scenario: Agent governance fallback
- **WHEN** OPA is unreachable during agent governance and fallback is `"deny"`
- **THEN** the agent invocation is denied with 503
