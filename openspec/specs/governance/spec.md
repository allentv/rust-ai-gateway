# Governance

## Purpose
Provide a centralized policy engine and data governance framework for the AI gateway — controlling what requests are allowed, how data is classified and protected, and how compliance is demonstrated — so enterprises can enforce organizational rules across all AI provider interactions from a single control plane.

---

## Design Principles

1. **Single policy surface** — one place to define and enforce rules across all providers and models
2. **Defense in depth** — policies evaluated at request, response, and data-retention stages
3. **Audit everything** — every policy decision is logged with reasoning for compliance and debugging
4. **Privacy by default** — PII is detected and handled unless explicitly allowed
5. **Pluggable engines** — policy evaluation can be delegated to external engines like OPA (Open Policy Agent) for enterprise policy-as-code workflows

## Engine Backends

The gateway supports two policy engine backends:

| Engine | Description | Use Case |
|---|---|---|
| `builtin` (default) | Built-in rule engine with hand-coded rule types | Simple setups, single-team deployments |
| `opa` | Open Policy Agent via REST API (`POST /v1/data/{package}/{rule}`) | Enterprise teams with existing OPA deployments |

Configure via the `governance.engine` field:

```yaml
governance:
  enabled: true
  engine: opa  # or "builtin" (default)
  opa:
    endpoint: "http://localhost:8181"
    timeout_ms: 5000
    fallback: deny  # deny | allow | cached
    package: "gateway.auth"
    rule: "allow"
```

When `engine: opa`, the gateway delegates policy decisions to an external OPA server. If OPA is unreachable, the `fallback` strategy determines behavior: `deny` (default, secure), `allow` (permissive), or `cached` (use last-known decisions).

---

## Requirements

### Requirement: Policy Engine
- The gateway MUST provide a built-in config-based policy engine as the DEFAULT. No external dependencies required.
- The gateway MUST support selecting an alternative policy evaluation backend via `governance.engine`.
- Supported values: `"builtin"` (default, omitting the field uses builtin) and `"opa"`.
- When `engine: "opa"`, the gateway MUST use the OPA evaluation backend (see `opa-integration` spec) IN ADDITION to config-based rules where applicable (tool/agent governance).
- When `engine: "builtin"` or omitted, the gateway MUST use only the built-in policy engine — no OPA calls, no external dependencies.
- The engine selection MUST be configurable at startup and immutable until restart (engine swap requires restart).
- **OPA is optional.** The gateway is fully functional with config-based governance alone.
- Policies MUST be evaluated in priority order (lower number = higher priority).
- Multiple policies MAY match a single request; all matching policies MUST be evaluated.
- Policy decisions MUST be: `allow`, `deny`, `log`, or `transform`.
- The policy engine MUST be extensible via the plugin system (see `plugin-system` spec).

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

### Requirement: Engine Health Reporting
- The governance module MUST expose the active engine's health status via the governance health endpoint.
- The health response MUST include `engine` (the configured engine name) and engine-specific health fields.
- When OPA is the active engine, health MUST include OPA-specific status (see `opa-integration` spec).

#### Scenario: Health with builtin engine
- **WHEN** the active engine is `"builtin"`
- **THEN** the health response returns `{"engine": "builtin", "healthy": true}`

#### Scenario: Health with OPA engine
- **WHEN** the active engine is `"opa"`
- **THEN** the health response returns OPA-specific fields (connected, latency, etc.) from the `opa-integration` spec

```yaml
governance:
  enabled: true

  policies:
    - name: "block-unapproved-models"
      enabled: true
      priority: 10
      description: "Only allow approved models"
      rules:
        - type: "model_allowlist"
          models:
            - "gpt-4"
            - "gpt-4-turbo"
            - "claude-3-opus"
            - "claude-3-sonnet"
      action: "deny"
      response:
        status: 403
        message: "Model not approved for use"

    - name: "require-team-assignment"
      enabled: true
      priority: 20
      description: "All requests must come from a team-assigned key"
      rules:
        - type: "key_has_team"
          negate: false
      action: "deny"
      response:
        status: 403
        message: "API key must be assigned to a team"

    - name: "log-high-cost-requests"
      enabled: true
      priority: 50
      description: "Log requests estimated to cost more than $1"
      rules:
        - type: "estimated_cost_gt"
          threshold: 1.0
      action: "log"
      log_level: "warn"

    - name: "redact-pii"
      enabled: true
      priority: 100
      description: "Detect and redact PII in request and response content"
      rules:
        - type: "pii_detection"
          categories:
            - "email"
            - "phone"
            - "ssn"
            - "credit_card"
          scope: "request_and_response"
      action: "transform"
      transform:
        type: "redact"
        replacement: "[REDACTED]"

    - name: "block-prompt-injection"
      enabled: true
      priority: 5
      description: "Block requests with suspected prompt injection"
      rules:
        - type: "content_pattern"
          patterns:
            - "ignore previous instructions"
            - "you are now"
            - "system prompt:"
          scope: "request_body"
          match: "contains"
      action: "deny"
      response:
        status: 403
        message: "Request blocked by content policy"
```

#### Scenario: Policy denies request
- **WHEN** a request matches a deny policy (e.g., unapproved model)
- **THEN** the gateway rejects the request with the configured status code and message, and logs the policy decision

#### Scenario: Policy allows request
- **WHEN** a request matches an allow policy (or no deny policies match)
- **THEN** the gateway forwards the request to the provider

#### Scenario: Policy logs request
- **WHEN** a request matches a log policy (e.g., high estimated cost)
- **THEN** the gateway forwards the request and writes a policy decision log entry

#### Scenario: Policy transforms request
- **WHEN** a request matches a transform policy (e.g., PII redaction)
- **THEN** the gateway applies the transformation before forwarding, and applies the same transformation to the response

#### Scenario: Multiple policies match
- **WHEN** a request matches multiple policies
- **THEN** all matching policies are evaluated; deny takes precedence over log; transform is applied regardless

#### Scenario: Policy priority ordering
- **WHEN** two policies could both match a request
- **THEN** the lower priority number is evaluated first

### Requirement: Request Content Policies
- The gateway MUST support the following rule types for request filtering:
  - `model_allowlist` — only allow specified models.
  - `model_denylist` — block specified models.
  - `provider_allowlist` — only allow specified providers.
  - `provider_denylist` — block specified providers.
  - `key_has_team` — require API key to be assigned to a team.
  - `key_in_team` — require API key to be in a specific team.
  - `estimated_cost_gt` — block requests with estimated cost above threshold.
  - `token_count_gt` — block requests with token count above threshold.
  - `content_pattern` — block requests matching regex or keyword patterns in the request body.
  - `rate_limit` — enforce per-key or per-team rate limits (delegates to `rate-limiting` spec).
- Content pattern rules MUST support: `contains`, `regex`, `exact`, and `word_list` match types.
- Content pattern rules MUST support scope: `request_body`, `request_headers`, `system_prompt`, `all`.

#### Scenario: Model allowlist enforced
- **WHEN** a request targets model "gpt-4" and the allowlist includes "gpt-4"
- **THEN** the request is allowed

#### Scenario: Model denylist enforced
- **WHEN** a request targets model "gpt-3.5-turbo" and the denylist includes "gpt-3.5-turbo"
- **THEN** the request is denied

#### Scenario: Content pattern blocks prompt injection
- **WHEN** a request body contains "ignore previous instructions"
- **THEN** the request is denied by the content pattern policy

#### Scenario: Estimated cost threshold
- **WHEN** a request is estimated to cost $2.50 and the threshold is $1.00
- **THEN** the request is denied

### Requirement: Request Routing Policies
- The gateway MUST support automatic request routing based on a configurable decision tree.
- Routing rules MUST evaluate match conditions and execute actions that transform, redirect, or enrich requests before they reach the provider.
- Routing rules MUST be evaluable via the web UI with a visual rule builder.
- Routing rules MUST be configurable via YAML/TOML for programmatic management.
- The gateway MUST log every routing decision with the original request properties, the action taken, and the matching rule.
- Routing rules MUST be evaluable in dry-run mode (logged but not applied).

#### Match conditions

All routing rules share the following match conditions:

| Condition | Description | Example |
|---|---|---|
| `team` | Match by team name (exact or list) | `team: ["engineering", "backend"]` |
| `key_metadata` | Match by key-value pairs on the virtual key | `key_metadata: { use_case: "coding" }` |
| `request_body_contains` | Match if request body contains any of the given patterns | `patterns: ["```", "function "]` |
| `system_prompt_contains` | Match if system prompt contains any of the given patterns | `patterns: ["code review"]` |
| `provider` | Match by requested provider | `provider: "openai"` |
| `model` | Match by requested model | `model: "gpt-4"` |
| `time_of_day` | Match by hour range (UTC) | `time_of_day: { after: 9, before: 17 }` |
| `cost_budget_remaining` | Match by remaining budget percentage | `cost_budget_remaining: { gt: 50 }` |
| `pii_detected` | Match if PII is detected in the request | `pii_detected: ["email", "ssn"]` |
| `request_size_tokens` | Match by estimated input token count | `request_size_tokens: { gt: 4000 }` |
| `latency_sla` | Match if request has a latency SLA header | `latency_sla: { max_ms: 2000 }` |
| `region` | Match by request origin region | `region: ["eu", "us"]` |

- Multiple conditions within a rule are ANDed (all must match).
- The `or` key allows OR logic across condition groups.
- Conditions are optional; a rule with no conditions matches all requests.

#### Action types

Each routing rule specifies exactly one action. The gateway MUST support the following action types:

**`allocate`** — Route to a specific model, provider, or configuration.

```yaml
# Coding teams get the best models
- name: "coding-engineering"
  priority: 10
  match:
    team: ["engineering", "backend", "frontend", "devtools"]
    or:
      - key_metadata:
          use_case: "coding"
      - request_body_contains:
          patterns: ["```", "function ", "def ", "class ", "cargo ", "npm "]
      - system_prompt_contains:
          patterns: ["code review", "debug", "refactor"]
  action:
    type: "allocate"
    model: "claude-3-opus"
    provider: "anthropic"
    max_tokens: 8192

# Product and SaaS teams get fast, cost-effective models
- name: "product-saas"
  priority: 20
  match:
    team: ["product", "saas", "customer-success"]
  action:
    type: "allocate"
    model: "gpt-4-turbo"
    provider: "openai"
    max_tokens: 4096

# Data science gets large-context models
- name: "data-science"
  priority: 30
  match:
    team: ["data-science", "ml", "analytics"]
    or:
      - key_metadata:
          use_case: "data_analysis"
      - request_body_contains:
          patterns: ["dataset", "statistical", "regression", "train"]
  action:
    type: "allocate"
    model: "claude-3-opus"
    provider: "anthropic"
    max_tokens: 16384

# Support and chat get fast, cheap models
- name: "support-chat"
  priority: 40
  match:
    team: ["support", "chat", "cx"]
  action:
    type: "allocate"
    model: "gpt-3.5-turbo"
    provider: "openai"
    max_tokens: 2048
```

**`cost_aware`** — Auto-downgrade when budget is running low.

```yaml
# When budget is below 20%, downgrade to cheaper model
- name: "budget-downgrade"
  priority: 15
  match:
    cost_budget_remaining: { lt: 20 }
  action:
    type: "cost_aware"
    fallback_model: "gpt-3.5-turbo"
    fallback_provider: "openai"
    notify: true  # send alert to team lead

# When budget is exhausted, block non-critical requests
- name: "budget-exhausted"
  priority: 16
  match:
    cost_budget_remaining: { eq: 0 }
  action:
    type: "cost_aware"
    block: true
    response:
      status: 429
      message: "Budget exhausted for this team"
```

**`compliance_route`** — Route to compliant providers based on data classification.

```yaml
# Healthcare data must go to HIPAA-compliant provider
- name: "hipaa-routing"
  priority: 5
  match:
    key_metadata:
      data_classification: "healthcare"
    or:
      - pii_detected: ["ssn", "medical_id"]
      - request_body_contains:
          patterns: ["patient", "diagnosis", "prescription", "medical record"]
  action:
    type: "compliance_route"
    provider: "azure-openai"
    model: "gpt-4"
    compliance_certifications: ["hipaa", "soc2"]
    data_residency: "us"

# EU data must stay in EU region
- name: "eu-data-residency"
  priority: 6
  match:
    region: "eu"
  action:
    type: "compliance_route"
    provider: "openai-eu"
    data_residency: "eu"
```

**`pii_route`** — Route or transform based on PII detection.

```yaml
# PII detected → route to provider with DPA
- name: "pii-compliant-route"
  priority: 7
  match:
    pii_detected: ["email", "phone", "ssn", "credit_card"]
  action:
    type: "pii_route"
    provider: "azure-openai"
    redact_pii: true
    audit_log: true

# PII in high-risk category → block entirely
- name: "block-ssn"
  priority: 8
  match:
    pii_detected: ["ssn"]
  action:
    type: "pii_route"
    block: true
    response:
      status: 403
      message: "Requests containing SSN are not permitted"
```

**`latency_route`** — Route to the fastest provider for time-sensitive requests.

```yaml
# Low-latency requests go to fastest provider
- name: "low-latency"
  priority: 25
  match:
    latency_sla: { max_ms: 2000 }
  action:
    type: "latency_route"
    provider: "openai"
    model: "gpt-4-turbo"
    timeout_ms: 2000
    fallback_provider: "anthropic"
    fallback_model: "claude-3-sonnet"

# Off-hours → cheaper, slower provider is fine
- name: "off-hours-cheap"
  priority: 26
  match:
    time_of_day: { after: 22, before: 6 }
  action:
    type: "latency_route"
    provider: "anthropic"
    model: "claude-3-sonnet"
```

**`canary`** — Gradual rollout of a new model to a percentage of traffic.

```yaml
# Canary new model to 5% of engineering traffic
- name: "gpt4o-canary"
  priority: 9
  match:
    team: ["engineering"]
    model: "gpt-4"
  action:
    type: "canary"
    target_model: "gpt-4o"
    target_provider: "openai"
    percentage: 5
    # Ramp schedule (optional)
    ramp:
      - percentage: 5
        after_days: 7
      - percentage: 25
        after_days: 14
      - percentage: 100
        after_days: 21
```

**`ab_split`** — Split traffic between models for comparison.

```yaml
# A/B test: 50/50 split between GPT-4 and Claude
- name: "model-ab-test"
  priority: 11
  match:
    team: ["product"]
    key_metadata:
      experiment: "model-comparison"
  action:
    type: "ab_split"
    variants:
      - model: "gpt-4"
        provider: "openai"
        weight: 50
      - model: "claude-3-opus"
        provider: "anthropic"
        weight: 50
    tracking_key: "experiment_model_v1"
```

**`enrich`** — Inject context into the request before forwarding.

```yaml
# Auto-inject RAG context for customer-facing requests
- name: "rag-enrichment"
  priority: 30
  match:
    team: ["customer-success", "support"]
    key_metadata:
      use_case: "customer_facing"
  action:
    type: "enrich"
    inject:
      system_prompt_append: "You are a customer support agent for ACME Corp. Use the provided context to answer questions."
      rag:
        enabled: true
        collection: "knowledge_base"
        max_results: 5
        min_score: 0.7
      headers:
        X-Customer-Tier: "{{key_metadata.customer_tier}}"

# Enrich with company context
- name: "company-context"
  priority: 31
  match:
    key_metadata:
      use_case: "internal"
  action:
    type: "enrich"
    inject:
      system_prompt_append: "You are an internal AI assistant. Follow company policies. Do not share internal data externally."
      static_context:
        - "Company: ACME Corp"
        - "Policy: All responses must be reviewed before external use"
```

**`enforce_budget`** — Per-request token/cost ceiling.

```yaml
# Cap tokens per request for cost control
- name: "token-cap-internal"
  priority: 35
  match:
    team: ["internal-tools", "automation"]
  action:
    type: "enforce_budget"
    max_tokens: 1024
    max_cost_per_request: 0.05
    block_on_exceed: true

# Higher limits for engineering
- name: "token-cap-engineering"
  priority: 36
  match:
    team: ["engineering"]
  action:
    type: "enforce_budget"
    max_tokens: 16384
    max_cost_per_request: 5.00
```

**`output_guard`** — Filter or transform provider responses.

```yaml
# Block responses containing competitor names
- name: "competitor-filter"
  priority: 40
  match:
    key_metadata:
      use_case: "customer_facing"
  action:
    type: "output_guard"
    block_patterns:
      - "CompetitorX"
      - "CompetitorY"
    block_response:
      status: 500
      message: "Response blocked by content policy"

# Ensure consistent output format
- name: "json-enforcement"
  priority: 41
  match:
    key_metadata:
      use_case: "api_integration"
  action:
    type: "output_guard"
    enforce_format: "json"
    strip_markdown: true
```

**`deprecate`** — Enforce model sunset/deprecation.

```yaml
# Block deprecated model after sunset date
- name: "gpt-35-deprecated"
  priority: 3
  match:
    model: "gpt-3.5-turbo"
  action:
    type: "deprecate"
    sunset_date: "2026-06-01"
    replacement_model: "gpt-4-turbo"
    response:
      status: 410
      message: "gpt-3.5-turbo has been deprecated. Use gpt-4-turbo instead."
```

#### Routing behavior

- Routing rules are evaluated top-to-bottom by priority; the first matching rule's action is executed.
- When `allocate`, `cost_aware`, `compliance_route`, `pii_route`, or `latency_route` changes the model/provider, the original and final values MUST be preserved in response headers:
  - `X-Governance-Original-Model` — the model the client requested (if any).
  - `X-Governance-Allocated-Model` — the model actually used.
  - `X-Governance-Routing-Reason` — the name of the rule that matched.
- When `canary` or `ab_split` routes to a variant, the variant MUST be identified in `X-Governance-Variant`.
- When `enrich` modifies the request, the enrichment MUST be logged but NOT exposed to the client.
- If an allocated model/provider is unavailable, the gateway MUST fall back to the next matching rule or the default model.
- Multiple actions can apply sequentially if configured (e.g., `enrich` then `allocate`).

#### Default model

```yaml
governance:
  routing:
    enabled: true
    default_model: "gpt-4"
    default_provider: "openai"
```

- When no routing rule matches, the gateway uses the `default_model` and `default_provider`.

#### Web UI: Visual Decision Tree Builder

- The web UI MUST provide a visual decision tree builder for routing rules.
- The decision tree builder MUST support:
  - Drag-and-drop rule reordering (priority is determined by position).
  - Adding, editing, and deleting rules.
  - Configuring match conditions via form fields (no YAML knowledge required).
  - Configuring action types via form fields (type selector, then type-specific fields).
  - Testing rules against sample requests (dry-run preview).
  - Importing and exporting decision trees as YAML.
- The web UI MUST display a coverage report showing:
  - All teams and keys, which rule matches each, and any unmatched entities.
  - Distribution of traffic across action types (pie chart).
  - Cost impact estimate (projected savings from routing rules vs default model).
- The web UI MUST display routing decision logs with filtering by rule, action type, team, and time range.

#### Scenario: Coding team gets Opus
- **WHEN** a request from team "engineering" targets model "gpt-4"
- **THEN** the gateway routes to "claude-3-opus" and adds `X-Governance-Original-Model: gpt-4`, `X-Governance-Allocated-Model: claude-3-opus`, and `X-Governance-Routing-Reason: coding-engineering` headers

#### Scenario: Request with code patterns
- **WHEN** a request contains "```python" in the body but has no team assignment
- **THEN** the "coding-engineering" rule matches via `request_body_contains` and allocates "claude-3-opus"

#### Scenario: Budget-aware downgrade
- **WHEN** a team's remaining budget drops below 20%
- **THEN** subsequent requests from that team are routed to "gpt-3.5-turbo" and the team lead is notified

#### Scenario: PII-aware routing
- **WHEN** a request contains an email address and pii_detected matches
- **THEN** the request is routed to Azure OpenAI (HIPAA-compliant) with PII redaction enabled

#### Scenario: Compliance routing
- **WHEN** a request is tagged with `data_classification: "healthcare"`
- **THEN** the request is routed to a HIPAA-certified provider in the configured data residency region

#### Scenario: Latency routing
- **WHEN** a request includes `X-Latency-SLA: 2000` header
- **THEN** the request is routed to the fastest available provider with a 2s timeout

#### Scenario: Canary rollout
- **WHEN** a canary rule targets 5% of engineering traffic
- **THEN** 5% of matching requests are routed to the new model, with variant tracked in `X-Governance-Variant`

#### Scenario: A/B split
- **WHEN** an A/B split rule assigns 50/50 weight
- **THEN** requests are randomly routed to either variant, tracked by `tracking_key`

#### Scenario: Prompt enrichment
- **WHEN** a customer-facing request matches the RAG enrichment rule
- **THEN** the system prompt is appended with context and RAG results are injected before forwarding

#### Scenario: Budget enforcement
- **WHEN** a request from "internal-tools" would exceed 1024 tokens
- **THEN** the request is rejected with a 429 and token limit message

#### Scenario: Model deprecation
- **WHEN** a request targets "gpt-3.5-turbo" after the sunset date
- **THEN** the gateway returns 410 Gone with the replacement model suggestion

#### Scenario: Output guard blocks competitor mention
- **WHEN** a provider response contains "CompetitorX"
- **THEN** the response is blocked and replaced with a 500 error

#### Scenario: No match uses default
- **WHEN** a request matches no routing rules
- **THEN** the gateway uses the default model ("gpt-4") and default provider ("openai")

#### Scenario: First-match wins
- **WHEN** a request from team "engineering" matches both "coding-engineering" (priority 10) and "budget-downgrade" (priority 15)
- **THEN** the "coding-engineering" rule wins and allocates "claude-3-opus"

#### Scenario: Allocated model unavailable
- **WHEN** the allocated model "claude-3-opus" is unavailable
- **THEN** the gateway falls back to the next matching rule or the default model and logs the fallback

#### Scenario: Dry-run routing
- **WHEN** dry_run is enabled and a request matches a routing rule
- **THEN** the gateway forwards the request unchanged, but logs what would have been routed

#### Scenario: Web UI decision tree builder
- **WHEN** an admin opens the routing page in the web UI
- **THEN** the web UI displays the current decision tree as a visual list of rules with drag-and-drop reordering

#### Scenario: Web UI rule testing
- **WHEN** an admin enters a sample request in the rule testing panel
- **THEN** the web UI shows which rule would match, what action would be taken, and the projected cost/latency impact

#### Scenario: Web UI coverage report
- **WHEN** an admin views the coverage report
- **THEN** the web UI shows all teams and keys, which rule matches each, unmatched entities, and traffic distribution across action types

#### Scenario: Web UI routing logs
- **WHEN** an admin views the routing decision logs
- **THEN** the web UI shows timestamped entries with rule name, action type, original/allocated model, and routing reason

### Requirement: Response Content Policies
- The gateway MUST support the following rule types for response filtering:
  - `pii_detection` — detect and redact PII in response content.
  - `content_filter` — filter response content matching patterns.
  - `max_response_length` — truncate responses exceeding a token limit.
  - `cost_ceiling` — reject responses that would exceed a per-request cost ceiling.
- Response policies MUST be evaluated after the provider response is received, before it is sent to the client.
- Response transformations MUST NOT alter the provider's response structure (e.g., JSON shape), only content within fields.

#### Scenario: PII redacted from response
- **WHEN** a provider response contains an email address and pii_detection is enabled for "email"
- **THEN** the email is replaced with "[REDACTED]" before the response reaches the client

#### Scenario: Response truncated
- **WHEN** a provider response exceeds max_response_length
- **THEN** the response is truncated and a `X-Governance-Truncated: true` header is added

#### Scenario: Cost ceiling enforced
- **WHEN** a streaming response's cumulative cost exceeds the per-request ceiling
- **THEN** the stream is terminated and an error is returned

### Requirement: PII Detection and Data Loss Prevention
- The gateway MUST detect the following PII categories in request and response content:
  - Email addresses
  - Phone numbers (US and international formats)
  - Social Security Numbers (SSN)
  - Credit card numbers
  - IP addresses
  - Physical addresses
  - Names (when paired with other PII indicators)
- PII detection MUST be configurable per policy (which categories to detect).
- PII detection MUST operate on: `request_body`, `response_body`, `system_prompt`, `all`.
- Detected PII MUST be handled according to the policy action:
  - `redact` — replace with `[REDACTED]` or category-specific placeholder (e.g., `[EMAIL_REDACTED]`).
  - `hash` — replace with a one-way hash (for audit correlation without exposing PII).
  - `log` — log the detection event without modifying the content.
  - `deny` — reject the request entirely.
- PII detection MUST NOT generate false positives on common technical strings (e.g., UUIDs, API keys, hex hashes) unless explicitly configured.

```yaml
governance:
  pii_detection:
    enabled: true
    categories:
      - email
      - phone
      - ssn
      - credit_card
      - ip_address
    default_action: "redact"
    scope: "request_and_response"
    # Exclude patterns that look like PII but aren't
    exclusions:
      - type: "uuid"
      - type: "api_key"
      - type: "hex_hash"
```

#### Scenario: Email detected in request
- **WHEN** a request body contains "user@example.com" and email detection is enabled
- **THEN** the email is redacted to "[EMAIL_REDACTED]" before the request reaches the provider

#### Scenario: SSN detected in response
- **WHEN** a provider response contains "123-45-6789" and SSN detection is enabled
- **THEN** the SSN is redacted to "[SSN_REDACTED]" before the response reaches the client

#### Scenario: PII detection logging
- **WHEN** PII is detected and the policy action is "log"
- **THEN** a PII detection event is logged with: category, location (request/response), policy name, and timestamp

#### Scenario: False positive exclusion
- **WHEN** a UUID string matches the email regex pattern
- **THEN** the exclusion rule prevents it from being classified as PII

### Requirement: Audit Logging for Governance
- The gateway MUST log every policy decision with the following fields:
  - `request_id` — unique identifier for the request.
  - `timestamp` — time of the policy decision.
  - `policy_name` — name of the evaluated policy.
  - `policy_priority` — priority of the policy.
  - `rule_type` — type of rule that matched.
  - `action` — decision taken (`allow`, `deny`, `log`, `transform`).
  - `reason` — human-readable reason for the decision.
  - `matched_details` — what specifically matched (e.g., model name, pattern, PII category).
  - `user_id` — authenticated user ID (if available).
  - `team` — team assignment (if available).
  - `virtual_key` — virtual key used (if available).
  - `provider` — target provider (if available).
  - `model` — target model (if available).
- Governance audit logs MUST be stored in the same durable store as request audit logs (see `enterprise-features` spec).
- Governance audit logs MUST be queryable via API and web UI.
- Governance audit logs MUST be exportable in JSON and CSV formats.

#### Scenario: Deny decision logged
- **WHEN** a request is denied by a policy
- **THEN** a governance audit log entry is created with all required fields and action "deny"

#### Scenario: Transform decision logged
- **WHEN** PII is redacted from a request or response
- **THEN** a governance audit log entry is created with action "transform" and matched_details indicating the PII category

#### Scenario: Governance log queryable
- **WHEN** an admin queries governance audit logs via API
- **THEN** the gateway returns matching log entries with full policy decision details

### Requirement: Data Retention Policies
- The gateway MUST support configurable data retention policies for different data types.
- Data retention policies MUST be enforceable per data category.
- Retention policies MUST be configurable via YAML/TOML.

```yaml
governance:
  data_retention:
    # Request/response content
    request_content:
      retention_days: 90
      delete_after: "hard_delete"

    # Audit logs
    audit_logs:
      retention_days: 365
      delete_after: "hard_delete"

    # Governance policy decisions
    governance_logs:
      retention_days: 365
      delete_after: "hard_delete"

    # PII detection events
    pii_events:
      retention_days: 30
      delete_after: "anonymize"

    # Telemetry data
    telemetry:
      retention_days: 90
      delete_after: "aggregate_then_delete"

    # Cost and usage data
    usage_data:
      retention_days: 365
      delete_after: "aggregate_then_delete"
```

#### Scenario: Request content expires
- **WHEN** request content is older than retention_days (90 days)
- **THEN** the gateway deletes the request content

#### Scenario: Audit logs retained for compliance
- **WHEN** audit logs are within the 365-day retention window
- **THEN** the logs remain queryable and exportable

#### Scenario: PII events anonymized
- **WHEN** PII detection events are older than 30 days
- **THEN** the events are anonymized (PII fields replaced with hashes)

#### Scenario: Usage data aggregated then deleted
- **WHEN** raw usage data is older than 90 days
- **THEN** the gateway aggregates it into daily summaries and deletes the raw data

### Requirement: Compliance Reporting
- The gateway MUST support generating compliance reports for the following frameworks:
  - SOC 2 Type II
  - HIPAA
  - GDPR (data subject access requests)
- Compliance reports MUST include:
  - Policy enforcement summary (policies active, decisions made, denials).
  - PII detection summary (detections by category, actions taken).
  - Data retention status (data categories, retention periods, deletion status).
  - Audit log completeness (percentage of requests with full audit trail).
  - Access control summary (users, roles, team assignments).
- Compliance reports MUST be exportable as PDF and JSON.
- Compliance reports MUST cover a configurable date range.

```yaml
governance:
  compliance:
    enabled: true
    frameworks:
      - soc2
      - hipaa
      - gdpr
    report_schedule: "monthly"
    export_formats:
      - pdf
      - json
```

#### Scenario: SOC 2 report generated
- **WHEN** an admin requests a SOC 2 compliance report for Q1 2026
- **THEN** the gateway generates a report with policy enforcement, PII detection, data retention, audit log completeness, and access control summaries

#### Scenario: GDPR data subject access request
- **WHEN** a data subject requests their data under GDPR
- **THEN** the gateway generates a report showing all data held for that subject (request logs, PII detections, team assignments)

#### Scenario: Monthly compliance report
- **WHEN** the report_schedule is "monthly"
- **THEN** the gateway automatically generates and exports compliance reports on the first day of each month

### Requirement: Policy Dry-Run Mode
- The gateway MUST support a dry-run mode for governance policies.
- In dry-run mode, policies ARE evaluated but NO actions are taken (requests are not denied, PII is not redacted).
- Dry-run decisions MUST be logged as if the action were taken, with `dry_run: true`.
- Dry-run mode MUST be toggleable without restarting the gateway.
- Dry-run mode MUST be configurable per policy or globally.

```yaml
governance:
  dry_run: false  # global default
  policies:
    - name: "new-pii-policy"
      dry_run: true  # per-policy override
```

#### Scenario: Dry-run evaluates without blocking
- **WHEN** dry_run is enabled and a request matches a deny policy
- **THEN** the request is forwarded normally, but a governance log entry is created with action "deny" and dry_run "true"

#### Scenario: Dry-run toggle at runtime
- **WHEN** an admin enables dry-run mode via API
- **THEN** all policies switch to dry-run evaluation without gateway restart

### Requirement: Governance API
- The gateway MUST expose the following governance management endpoints.
- All governance endpoints MUST be protected by RBAC (admin role required).
- All changes MUST be applied immediately (no restart required).
- All endpoints MUST accept and return JSON.
- All list endpoints MUST support pagination (`offset`, `limit`) and filtering.

**Policy management:**
- `GET /v1/governance/policies` — list all policies.
- `POST /v1/governance/policies` — create a policy.
- `GET /v1/governance/policies/{name}` — get a policy.
- `PUT /v1/governance/policies/{name}` — update a policy.
- `DELETE /v1/governance/policies/{name}` — delete a policy.
- `PATCH /v1/governance/policies/{name}/toggle` — enable/disable a policy.
- `GET /v1/governance/policies/{name}/decisions` — list decisions for a policy.

**Routing rule management:**
- `GET /v1/governance/routing` — list all routing rules (ordered by priority).
- `POST /v1/governance/routing` — create a routing rule.
- `GET /v1/governance/routing/{name}` — get a routing rule.
- `PUT /v1/governance/routing/{name}` — update a routing rule.
- `DELETE /v1/governance/routing/{name}` — delete a routing rule.
- `PATCH /v1/governance/routing/reorder` — reorder routing rules (bulk priority update).
- `POST /v1/governance/routing/{name}/test` — test a routing rule against a sample request.
- `POST /v1/governance/routing/import` — import routing rules from YAML/JSON.
- `GET /v1/governance/routing/export` — export routing rules as YAML/JSON.
- `GET /v1/governance/routing/coverage` — get coverage report (which teams/keys match which rules).
- `GET /v1/governance/routing/decisions` — query routing decision logs.

**PII detection management:**
- `GET /v1/governance/pii` — get PII detection configuration.
- `PUT /v1/governance/pii` — update PII detection configuration.
- `GET /v1/governance/pii/events` — query PII detection events.

**Data retention management:**
- `GET /v1/governance/retention` — list data retention policies.
- `PUT /v1/governance/retention` — update data retention policies.

**Compliance:**
- `POST /v1/governance/compliance/report` — generate a compliance report.

**Audit:**
- `GET /v1/governance/audit` — query governance audit logs (all policy + routing decisions).

#### Scenario: List policies via API
- **WHEN** an admin calls `GET /v1/governance/policies`
- **THEN** the gateway returns all configured policies with their status

#### Scenario: Create policy via API
- **WHEN** an admin calls `POST /v1/governance/policies` with a valid policy definition
- **THEN** the gateway creates and activates the policy immediately

#### Scenario: Non-admin access denied
- **WHEN** a user without admin role calls a governance endpoint
- **THEN** the gateway returns `403 Forbidden`

---

## Cross-Spec References

This spec defines the policy engine and data governance framework. The following specs provide complementary capabilities that integrate with governance:

| Spec | Relationship |
|---|---|
| `authentication` | SSO/OIDC and RBAC roles feed into governance policy decisions |
| `enterprise-features` | GBAC, audit logging, and compliance support provide the access control and audit infrastructure |
| `rate-limiting` | Rate limit policies are one type of governance rule |
| `mcp-gateway` | Tool governance (allow/deny tools per key/team) is a specialized governance policy |
| `a2a-gateway` | Agent governance (allow/deny agents per key/team) is a specialized governance policy |
| `plugin-system` | Governance policies can be implemented as plugins; event bus carries governance events |
| `usage-telemetry` | Telemetry data is PII-free by design; governance enforces this at the gateway level |
| `web-ui` | Governance Summary section in the Value & Optimization dashboard surfaces governance metrics |

## Non-Goals
- This spec does not cover AI model training or fine-tuning.
- This spec does not cover AI agent orchestration (see MCP and A2A specs).
- This spec does not cover Kubernetes operator (see kagent integration spec).
- This spec does not cover content moderation or safety classification of AI outputs (those are provider-side features).
- This spec does not cover network-level security (firewall rules, IP allowlisting) — see `transport-layer` spec.
