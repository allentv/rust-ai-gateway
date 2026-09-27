## Why

The governance spec defines a built-in policy engine with hand-coded rule types (model allowlist, content patterns, cost thresholds, etc.). Enterprise teams already manage complex authorization and compliance policies in OPA (Open Policy Agent) — the de facto standard for cloud-native policy-as-code. Without OPA integration, teams must duplicate policy logic across the gateway and their OPA deployment, creating drift and operational overhead.

Integrating OPA lets the gateway delegate policy decisions to external Rego policies while keeping the built-in engine as the default for simple setups.

## What Changes

- **New OPA client** in `gateway-core` — HTTP client that evaluates Rego policies via OPA's REST API (`POST /v1/data/<package>/<rule>`)
- **OPA policy engine adapter** — implements a `PolicyEngine` trait that wraps OPA evaluation, translating gateway request context into OPA input and interpreting OPA results as gateway policy decisions (`allow`, `deny`, `log`, `transform`)
- **Config schema** — `OpaConfig` in `gateway-config` with connection settings, bundle polling, fallback behavior, and timeout
- **Middleware integration** — governance middleware routes policy evaluation to either the built-in engine or OPA based on config
- **Policy bundle hot-reload** — optional Wasm bundle or REST bundle download with periodic polling for updates
- **Fallback strategy** — when OPA is unreachable, configurable behavior: deny-all, allow-all, or use cached last-known decision
- **Observability** — OPA evaluation latency, decision counts, and error rates exposed via tracing and Prometheus metrics

No breaking changes to existing built-in governance — OPA is opt-in.

## Capabilities

### New Capabilities

- `opa-integration`: OPA client, policy evaluation adapter, config schema, bundle hot-reload, fallback behavior, observability

### Modified Capabilities

- `governance`: Add a new `engine` field to governance config (`builtin` or `opa`) that selects the policy evaluation backend; update the policy engine to support pluggable backends

### Unmodified Capabilities

- All other specs remain unchanged
