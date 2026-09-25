## Why

The gateway needs a configurable plugin architecture so users can extend behavior (audit logging, metrics, alerting, header injection) without modifying core code. The event bus foundation already exists (`gateway-events` crate); this change adds the full plugin lifecycle, priority pipeline, config schema, and built-in plugins.

## What Changes

- Add `PluginRegistry` for registering and managing plugins by priority
- Implement priority-ordered plugin pipeline (execute plugins in priority order per event)
- Add plugin config schema to `gateway-config` (`PluginConfig` with name, enabled, priority, subscribe_to, config)
- Implement 6 built-in plugins: header-injection, audit-logger, metrics-exporter, alerting, provider-health-monitor, cache-warmer
- Wire plugin pipeline into the event bus publish flow
- Add plugin metrics via OpenTelemetry (execution count, error count, latency)
- Add plugin error handling (log and skip, never crash gateway)

## Capabilities

### Modified Capabilities
- `event-api`: Plugin pipeline execution added to EventBus publish flow
- `http-api`: Plugin config section added to GatewayConfig
- `observability`: Plugin metrics instruments added

## Risks

- **Priority ordering complexity**: Multiple plugins on same priority need deterministic ordering. Mitigation: sort by registration order for equal priorities.
- **Plugin errors blocking pipeline**: A misbehaving plugin could delay event processing. Mitigation: timeout per plugin handler, log and skip on error.
