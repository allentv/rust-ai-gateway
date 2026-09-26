## Context

The gateway has integration tests (API-level, mock providers) and E2E tests (K8s, observability assertions). Neither captures user-acceptance scenarios from a customer's perspective. The `integration-tests` change (0/20 tasks) covers endpoint correctness; this design covers workflow correctness — what a user actually does and expects.

Existing test infrastructure: `cargo test` for unit/integration, K8s E2E scripts in `tests/e2e/`, load tests in `tests/load/`. The UAT framework should compose with these, not replace them.

## Goals / Non-Goals

**Goals:**
- YAML-driven test cases that describe user workflows declaratively
- Zero code changes required to add new test scenarios
- Example data support: reusable fixtures via `${example.name}` syntax
- Validation against observability APIs (metrics, logs, traces) — no internal state coupling
- Runner that discovers, executes, and reports on test cases
- Customer-contributable test cases via a `custom/` directory

**Non-Goals:**
- Replacing existing unit/integration/E2E tests
- Real-time monitoring or continuous validation (that's observability's job)
- Provider-specific test cases (provider correctness is tested elsewhere)
- GUI-based test authoring (YAML is sufficient for v1)

## Decisions

### Decision 1: YAML test case schema

**Chosen**: Each test case is a standalone YAML file with a fixed schema.

**Schema**:
```yaml
id: uat-001
name: "Basic chat completion"
description: "User sends a prompt and receives a response"
category: core

# Optional reusable fixtures — referenceable via ${example.name}
examples:
  api_key: "sk-tib-abc123"
  model: "gpt-4"
  base_url: "http://localhost:8080"
  headers:
    Authorization: "Bearer ${example.api_key}"
    Content-Type: "application/json"

workflow:
  - action: configure
    target: gateway
    inputs:
      provider: openai
      model: ${example.model}
  - action: request
    target: ${example.base_url}/v1/chat/completions
    inputs:
      method: POST
      headers: ${example.headers}
      body:
        model: ${example.model}
        messages:
          - role: user
            content: "Hello"
  - action: observe
    target: response
    outputs:
      - status_code
      - body

expected_outcomes:
  - http_status: 200
  - response_body:
      path: $.choices[0].message.content
      exists: true

validation:
  - type: http_status
    step: 1
    expected: 200
  - type: metric_exists
    metric: tributary_requests_total
```

**Rationale**: YAML is human-editable, diffable, and familiar to the target audience (ops/engineers). JSON Schema can validate structure; no custom DSL needed.

**Alternative considered**: Rust test macros — rejected because adding cases requires code changes and recompilation.

### Decision 2: Runner as a subcommand

**Chosen**: `gateway-cli uat` subcommand (not a separate binary).

**Rationale**: Ships with the gateway binary, no separate distribution. Reuses CLI infrastructure (clap, config loading). Can be added to CI as `gateway-cli uat --category core`.

**Alternative considered**: Separate `gateway-uat` binary — rejected for distribution simplicity.

### Decision 3: Example data with variable substitution

**Chosen**: Test cases include an optional `examples` section for reusable fixtures. Workflow steps reference examples via `${example.name}` syntax.

**Rationale**: Customers often have the same API keys, model names, and base URLs across multiple test cases. Examples reduce duplication and make test cases more readable. The `${example.name}` syntax is familiar (matches `${ENV_VAR}` used in gateway config).

**Example**:
```yaml
examples:
  api_key: "sk-tib-abc123"
  model: "gpt-4"
  base_url: "http://localhost:8080"
workflow:
  - action: request
    target: ${example.base_url}/v1/chat/completions
    inputs:
      headers:
        Authorization: "Bearer ${example.api_key}"
```

**Alternative considered**: Separate fixture files — rejected for simplicity; inline examples are self-contained and easier to share.

### Decision 4: Validation via observability APIs

**Chosen**: Outcomes are validated by querying the gateway's own observability endpoints (`/v1/errors/stats`, `/v1/providers/health`, OTel metrics).

**Rationale**: No internal state coupling. Tests run against a real gateway instance. Validation logic is generic — the same HTTP client that a customer would use.

**Alternative considered**: Direct database/log inspection — rejected for coupling and portability.

### Decision 4: Customer contribution model

**Chosen**: Customers add YAML files to `tests/uat/cases/custom/`. Runner auto-discovers them.

**Rationale**: Lowest friction. No PR required for customer-specific scenarios. Git-ignorable for private custom cases.

**Risk**: Customer YAML may be malformed. Runner validates schema before execution and reports errors clearly.

### Decision 5: Scope of initial test cases

**Chosen**: 5 initial categories with 1-2 cases each:

| Category | Case | What it validates |
|---|---|---|
| core | Basic chat completion | Request → response flow |
| core | Streaming chat completion | SSE chunk delivery |
| auth | API key required | 401 on missing key |
| routing | Model routing | Request reaches correct provider |
| observability | Metrics emitted | Request produces metrics |

More cases added incrementally as real customer scenarios emerge.

## Risks / Trade-offs

- **YAML schema drift**: As test cases grow, the schema may need extension. Mitigation: version the schema (`schema_version: 1`) and validate on load.
- **Observability coupling**: If observability endpoints change, validation breaks. Mitigation: validation queries are configurable per test case, not hardcoded.
- **Customer YAML quality**: Malformed cases could block the runner. Mitigation: fail gracefully on individual case errors, continue execution, report in summary.
- **Example data sensitivity**: Customers may put real API keys in examples. Mitigation: document that examples should use placeholder values; runner warns on obvious real keys (e.g., `sk-` prefix).
