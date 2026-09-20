## Why

The per-key rate limit is already specified (see the `rate-limiting` spec) and `AuthConfig` exposes a `rate_limit` field, but the wiring is incomplete: only per-provider limiting is active. Requests are not throttled per API key, so one abusive key can exhaust a shared provider quota.

## What Changes

- Enforce `AuthConfig.rate_limit` per API key using the existing governor token bucket primitives.
- Apply the per-key check in the rate-limit middleware alongside the per-provider check, keyed off the bearer token (the same key the `auth` middleware validates).
- Rate-limited key requests return 429 with a `Retry-After` header, identical to the provider path.
- No config-schema changes — `AuthConfig.rate_limit` already exists.

## Capabilities

This change implements the already-specified **Per-key rate limiting** requirement in `openspec/specs/rate-limiting/spec.md`; no requirement text changes.

### New Capabilities

_None._

### Modified Capabilities

_None removed or renamed._ Set `skip_specs: true` — the requirement already exists; this is implementation work only.

## Impact

- `crates/gateway-core/src/middleware/rate_limit_layer.rs` — keyed limiting
- `crates/gateway-core/src/middleware/` tests
- API startup wiring in `crates/gateway-api/` (AppState)
- No schema or public API breaks.