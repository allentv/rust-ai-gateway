## Why

The observability spec already requires per-provider request-count, token, latency, and error-rate metrics, and telemetry init returns a usable meter — but no instruments actually record, so the Grafana dashboard (`dashboards/gateway.json`) has nothing to plot.

## What Changes

- Create counters, histograms, and an error counter off the meter returned by `telemetry::init`.
- Record metrics in the middleware/handlers: request count per provider, token usage per provider, request latency per provider, and error rate per provider.
- Record cost per provider from the pricing module where available.
- Keep disabled (`no-op`) telemetry fully functional.

## Capabilities

This change implements the already-specified **Metrics** requirement in `openspec/specs/observability/spec.md`; no requirement text changes.

### New Capabilities

_None._

### Modified Capabilities

_None removed or renamed._ Set `skip_specs: true` — the requirements already exist; this is implementation work only.

## Impact

- `crates/gateway-core/src/middleware/` — metric recording in cost/telemetry layers
- `crates/gateway-core/src/telemetry/` — instrument helpers
- `dashboards/gateway.json` already targets these metric names
- No schema or public API breaks.