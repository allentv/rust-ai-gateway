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