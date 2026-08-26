## Why

There are no end-to-end integration tests against the running HTTP surface (`crates/gateway-api`). Unit tests cover the pieces, but nothing verifies `/v1/chat/completions`, streaming, `/health`, `/v1/models`, rate limiting, caching, or auth as wired through the axum router.

## What Changes

- Add `crates/gateway-api/tests/` with HTTP integration tests spinning up the router against a test state.
- Cover: non-streaming and streaming chat completions, `/health` and `/ready`, `/v1/models`, error mapping, rate limiting (429), caching hit/miss, and auth (401).
- Provide mock provider HTTP servers and test helpers/fixtures.
- **BREAKING**: none — tests only, no production behavior changes.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

_None removed or renamed._ Set `skip_specs: true` — tests assert existing specified behavior; no requirement text changes.

## Impact

- `crates/gateway-api/tests/` — new integration test crate surface
- Mock providers and test config fixtures
- No runtime impact.