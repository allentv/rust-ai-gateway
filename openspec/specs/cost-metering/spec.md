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