## Purpose

Delta spec for the existing `governance` capability. Adds the `engine` selection field to governance configuration, enabling an optional OPA policy evaluation backend. **Config-based governance remains the default and primary approach** — OPA is an opt-in alternative for teams that need externalized Rego-based policy management.

---

## MODIFIED Requirements

### Requirement: Policy Engine (modified)

- The gateway MUST provide a built-in config-based policy engine as the DEFAULT. No external dependencies required.
- The gateway MUST support selecting an alternative policy evaluation backend via `governance.engine`.
- Supported values: `"builtin"` (default, omitting the field uses builtin) and `"opa"`.
- When `engine: "opa"`, the gateway MUST use the OPA evaluation backend (see `opa-integration` spec) IN ADDITION to config-based rules where applicable (tool/agent governance).
- When `engine: "builtin"` or omitted, the gateway MUST use only the built-in policy engine — no OPA calls, no external dependencies.
- The engine selection MUST be configurable at startup and immutable until restart (engine swap requires restart).
- **OPA is optional.** The gateway is fully functional with config-based governance alone.

```yaml
governance:
  enabled: true
  engine: "builtin"  # "builtin" | "opa"

  # builtin engine config (existing spec)
  policies: [...]

  # opa engine config (new, see opa-integration spec)
  opa:
    endpoint: "http://localhost:8181"
    timeout_ms: 5000
    fallback: "deny"
```

#### Scenario: Default engine is builtin
- **WHEN** `governance.engine` is omitted
- **THEN** the gateway uses the built-in policy engine

#### Scenario: OPA engine selected
- **WHEN** `governance.engine` is `"opa"` and `governance.opa.endpoint` is configured
- **THEN** the gateway evaluates policies via OPA (see `opa-integration` spec)

#### Scenario: Invalid engine value
- **WHEN** `governance.engine` is set to an unrecognized value
- **THEN** the gateway rejects the configuration at startup with a validation error

#### Scenario: OPA engine without endpoint
- **WHEN** `governance.engine` is `"opa"` but `governance.opa` is not configured
- **THEN** the gateway rejects the configuration at startup with a validation error

### Requirement: Engine Health Reporting (added)

- The governance module MUST expose the active engine's health status via the governance health endpoint.
- The health response MUST include `engine` (the configured engine name) and engine-specific health fields.
- When OPA is the active engine, health MUST include OPA-specific status (see `opa-integration` spec).

#### Scenario: Health with builtin engine
- **WHEN** the active engine is `"builtin"`
- **THEN** the health response returns `{"engine": "builtin", "healthy": true}`

#### Scenario: Health with OPA engine
- **WHEN** the active engine is `"opa"`
- **THEN** the health response returns OPA-specific fields (connected, latency, etc.) from the `opa-integration` spec
