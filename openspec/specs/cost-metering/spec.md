# Cost Metering

## Purpose
Track token usage and estimated cost per request, key, and provider so usage can be reported and billed.

## Requirements

### Requirement: Usage recording and aggregation
- The gateway MUST track token usage per provider using lock-free counters (`AtomicU64`) and an `RwLock<HashMap>` for per-provider tracking.
- `record_request(provider, usage)` MUST record token usage for a provider.
- `stats()` MUST return aggregated `MeteringStats` across providers.
- Metering MUST respect the `MeteringConfig::enabled` flag; disabled metering MUST be a no-op reporting empty stats.

#### Scenario: Record usage and read stats
- **WHEN** requests are recorded for a provider
- **THEN** stats reflect accumulated request and token counts for that provider

#### Scenario: Metering disabled
- **WHEN** metering is disabled in config
- **THEN** recording is a no-op and stats report no activity

### Requirement: Cost estimation
- The gateway MUST define pricing models per provider/model.
- Cost MUST be calculated from token usage (prompt and completion tokens) using per-token pricing.

#### Scenario: Cost computed from usage
- **WHEN** usage for a model with known pricing is recorded
- **THEN** the estimated cost is calculated from prompt and completion token counts

#### Scenario: Usage recorded from responses
- **WHEN** a non-streaming response with token usage passes through the cost meter layer
- **THEN** the token usage is recorded for the serving provider

### Requirement: Per-virtual-key cost tracking
- The gateway MUST track cost per virtual key.
- The gateway MUST enforce budget limits per virtual key.
- The gateway MUST provide API endpoints to query virtual key usage and cost.

#### Scenario: Cost recorded per virtual key
- **WHEN** a request is processed with a virtual key
- **THEN** the gateway records the cost for that virtual key

#### Scenario: Budget enforcement
- **WHEN** a virtual key exceeds its budget
- **THEN** the gateway returns `429 Too Many Requests`

#### Scenario: Virtual key usage query
- **WHEN** a user queries virtual key usage via API
- **THEN** the gateway returns usage and cost data for that virtual key

### Requirement: Per-team cost tracking
- The gateway MUST track cost per team.
- The gateway MUST enforce team budget limits.
- The gateway MUST provide API endpoints to query team usage and cost.

#### Scenario: Cost recorded per team
- **WHEN** a request is processed with a virtual key assigned to a team
- **THEN** the gateway records the cost for that team

#### Scenario: Team budget enforcement
- **WHEN** a team exceeds its budget
- **THEN** the gateway returns `429 Too Many Requests`

#### Scenario: Team usage query
- **WHEN** a user queries team usage via API
- **THEN** the gateway returns usage and cost data for that team

### Requirement: Cost API endpoints
- The gateway MUST provide API endpoints for cost management:
  - `GET /v1/cost/usage` — get usage and cost data
  - `GET /v1/cost/usage/{virtual_key}` — get usage and cost data per virtual key
  - `GET /v1/cost/usage/team/{team_id}` — get usage and cost data per team
  - `GET /v1/cost/pricing` — get pricing models per provider/model

#### Scenario: Get usage and cost data
- **WHEN** a request is made to `GET /v1/cost/usage`
- **THEN** the gateway returns usage and cost data

#### Scenario: Get usage and cost data per virtual key
- **WHEN** a request is made to `GET /v1/cost/usage/{virtual_key}`
- **THEN** the gateway returns usage and cost data for that virtual key

#### Scenario: Get usage and cost data per team
- **WHEN** a request is made to `GET /v1/cost/usage/team/{team_id}`
- **THEN** the gateway returns usage and cost data for that team

#### Scenario: Get pricing models
- **WHEN** a request is made to `GET /v1/cost/pricing`
- **THEN** the gateway returns pricing models per provider/model

### Requirement: Usage and cost response headers
- The gateway MUST add response headers with token usage for non-streaming chat completions when metering is enabled: `x-tributary-usage-input-tokens` (prompt tokens), `x-tributary-usage-output-tokens` (completion tokens), and `x-tributary-usage-total-tokens` (total tokens).
- When the `CostEstimate` metric type is enabled, the gateway MUST also add `x-tributary-cost-micros` with the estimated cost of the request in micro-dollars.
- Header emission MUST respect `MeteringConfig.enabled`; disabled metering MUST add no usage or cost headers.
- Streaming responses MUST NOT carry final usage/cost headers (response headers are sent before the stream completes).
- The API server MUST include these header names in CORS `Access-Control-Expose-Headers` so browser clients can read them.

#### Scenario: Headers on non-streaming completion
- **WHEN** a non-streaming chat completion succeeds with metering enabled and the `CostEstimate` metric enabled
- **THEN** the response includes `x-tributary-usage-input-tokens`, `x-tributary-usage-output-tokens`, `x-tributary-usage-total-tokens`, and `x-tributary-cost-micros`

#### Scenario: Metering disabled emits no headers
- **WHEN** metering is disabled in config
- **THEN** responses carry no usage or cost headers

#### Scenario: Cost fallback for unknown model
- **WHEN** the response model is not in the pricing table
- **THEN** the cost header still carries the fallback estimate computed from default pricing

### Requirement: Streaming usage passthrough
- The gateway MUST forward the provider's terminal token-usage chunk in streaming responses when the client requested usage (e.g. `stream_options.include_usage` for OpenAI-compatible providers).
- Usage received from a streamed response MUST be recorded by the cost meter for the serving provider.
- The gateway MUST NOT buffer the streaming body to compute usage itself; streamed usage is recorded only when the provider supplies it.

#### Scenario: Streamed usage forwarded and recorded
- **WHEN** a client streams a chat completion with `stream_options.include_usage`
- **THEN** the final SSE chunk carries the provider's usage and the cost meter records the tokens for the serving provider

#### Scenario: Stream without usage request
- **WHEN** a client streams a chat completion without requesting usage
- **THEN** the response passes through unchanged and no usage is recorded for the stream