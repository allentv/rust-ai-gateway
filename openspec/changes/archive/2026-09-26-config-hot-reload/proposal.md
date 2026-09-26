## Why

Configuration is validated only at startup, so any change to providers, limits, or routing requires a full gateway restart. For a long-running proxy, hot-reloading config without downtime is a core operational requirement.

## What Changes

- Watch the active config file and reload on change.
- Re-validate the reloaded config; apply it only if valid, otherwise keep the previous config and log the failure.
- Rebuild runtime state derived from config (rate limiters, cache settings, auth keys, routing) from the new config.
- Notify via logging that a reload occurred.
- No changes to config file formats or schema — **BREAKING**: none.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `configuration`: add a **Config hot-reload** requirement defining reload-on-change, validation-before-apply, and fail-safe behavior.

## Impact

- `crates/gateway-config` — file-watch/reload helper
- `crates/gateway-core` — signature for re-deriving middleware/router state from a new `GatewayConfig`
- `crates/gateway-api` — watch loop startup, state rebuild
- No config surface changes; existing configs remain valid.