## Why

Self-hosted customers operate the gateway on their own infrastructure and pay providers directly; they need token usage and estimated cost per request exposed to their own dashboards and client-side tooling. Today usage/cost is only recorded server-side (non-streaming only) — clients cannot track it themselves, and streaming usage is dropped entirely.

## What Changes

- **Usage and cost response headers** on non-streaming chat completions: `x-tributary-usage-input-tokens`, `x-tributary-usage-output-tokens`, `x-tributary-usage-total-tokens`, and `x-tributary-cost-micros` (µUSD from `estimate_cost_micros`).
- Headers gated on `metering.enabled`; the cost header additionally on the `CostEstimate` metric type. Disabled metering → no headers.
- CORS `Access-Control-Expose-Headers` includes the new header names so browser clients can read them.
- **Streaming usage passthrough**: preserve the provider's terminal `usage` chunk (OpenAI `stream_options.include_usage`, Anthropic equivalent) instead of dropping it, and record that usage in the cost meter. Streaming responses still carry no usage/cost headers — headers commit before the body streams; the in-body usage chunk is the streaming mechanism.
- No config changes: all gating reuses existing `MeteringConfig`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cost-metering`: adds two requirements — "Usage and cost response headers" (header emission, gating, non-streaming-only) and "Streaming usage passthrough" (forwarded terminal usage chunk, meter recording).

## Impact

- `crates/gateway-core/src/middleware/cost_meter_layer.rs` — set response headers from the already-parsed `ChatResponse` usage.
- `crates/gateway-core/src/providers/openai/mod.rs`, `providers/anthropic/mod.rs` — map provider stream usage into `ChatChunk.usage` instead of `None`.
- `crates/gateway-api/src/handlers/chat.rs` — SSE serialization includes the usage chunk; `crates/gateway-api/src/main.rs` — CORS expose-headers list.
- Tests: cost meter layer header assertions, provider stream usage parsing, SSE `include_usage` handler test.
- No new dependencies.