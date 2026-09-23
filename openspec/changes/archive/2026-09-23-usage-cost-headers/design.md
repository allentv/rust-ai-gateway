# Design — Usage/Cost Headers and Streaming Usage

## Context

`CostMeterLayer` (crates/gateway-core/src/middleware/cost_meter_layer.rs) intercepts chat responses, parses `ChatResponse.usage` from non-streaming bodies, records it, and estimates cost via `pricing::estimate_cost_micros`. Streaming responses today never reach the meter: OpenAI/Anthropic providers map every streamed chunk with `usage: None` (dropping the provider's terminal usage chunk), and `chat.rs` re-serializes those chunks to SSE. CORS is configured in gateway-api via tower-http (`cors` feature already enabled). Motivation: proposal.md — Why.

## Goals / Non-Goals

**Goals**
- Non-streaming responses expose exact usage + estimated cost via headers, gated by existing `MeteringConfig`.
- Provider-supplied streamed usage reaches clients (terminal SSE chunk) and the cost meter.
- No new dependencies, no new config fields, no stream buffering.

**Non-Goals**
- Gateway-side token counting (no tokenizer) — if a provider sends no usage, nothing is recorded.
- Usage/cost headers on streaming responses (impossible: headers are sent before the stream completes).
- Per-key or per-team pricing overrides — cost headers use the same `estimate_cost_micros` pricing as the cost API.

## Decisions

1. **Header namespace `x-tributary-*`.** Follows the `x-ratelimit-*` precedent for gateway-enriched request metadata; usage is body-only across OpenAI/Anthropic/Google today, so there's no collision with provider headers. Names: `x-tributary-usage-input-tokens`, `x-tributary-usage-output-tokens`, `x-tributary-usage-total-tokens`, `x-tributary-cost-micros` (µUSD).

2. **Headers set in `CostMeterLayer`, not the chat handler.** The layer already buffers and parses the non-streaming body to extract usage; recording and header emission share that one parse. It has the `Response` in hand before returning, so setting headers is a map insertion. No new middleware.

3. **Gating reuses `MeteringConfig`.** Usage headers require `enabled`; the cost header additionally requires `CostEstimate` in `metrics` (the same flag that gates server-side cost recording). Zero new config surface, and disabled metering provably emits nothing.

4. **Streaming: map provider usage into `ChatChunk.usage`, emit on the terminal chunk.**
   - OpenAI: `stream_options.include_usage` produces a final chunk whose `usage` is set — currently discarded; propagate it.
   - Anthropic: `input_tokens` arrive in `message_start`, `output_tokens` in the final `message_delta`; accumulate and attach usage to the terminal chunk.
   - The SSE writer in `chat.rs` serializes `ChatChunk` as-is, so a populated `usage` field flows through without buffering. Recording happens when the terminal chunk passes the cost meter path (the existing `use_extension_provider`/record path reuses `record_request` with the streamed usage).
   *Alternative rejected*: buffering the whole stream to reconstruct usage — violates the no-buffering streaming constraint for marginal benefit.

5. **CORS expose-list.** Add the four header names to `Access-Control-Expose-Headers` in gateway-api's CORS layer. Browser clients otherwise cannot read them cross-origin; the list is static (no config needed).

## Risks / Trade-offs

- [Cost header is an estimate, not the invoice] → Documented as estimated; unknown models fall back to default pricing and clamp ≥1µ — same semantics as `GET /v1/cost/stats`, so dashboards are consistent.
- [Anthropic usage accumulation adds provider state per stream] → Bounded: two counters (input/output) per stream, cleared at stream end; no per-chunk allocation beyond the terminal chunk.
- [Large `usage` fields on some providers burn SSE bytes] → Terminal chunk only, matches what providers already emit natively.
- [Middleware ordering: cache layer may serve a cached response before the cost layer?] → Cache and cost layers both wrap chat routes; the cost layer records on responses that pass through it. Cached responses already carry recorded usage from the original request — verify ordering during implementation (task 3.1 asserts headers on both fresh and cached paths as applicable).

## Migration Plan

1. Ship provider stream-usage mapping + header emission + CORS expose-list together (all additive).
2. No config migration: existing `metering.enabled` configs behave identically, now with extra headers when enabled.
3. Rollback: revert the commit; headers disappear, streaming behaves as before.

## Open Questions

None. (Header names are ours to choose; gzip/compression of headers is irrelevant.)