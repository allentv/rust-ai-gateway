# Design — Telemetry Metrics Instruments

## Context

`telemetry::init` returns a `(Tracer, Meter)` pair. The `Meter` is passed into middleware but no instruments are created — counters, histograms, and the Grafana dashboard (`dashboards/gateway.json`) exist but record nothing. The observability spec already requires per-provider request count, token usage, latency, and error rate metrics. Motivation: see proposal.md — Why.

## Goals / Non-Goals

**Goals**
- Create OTel instruments (counters, histograms) from the meter at startup.
- Record request count, token usage, latency, and error rate per provider in existing middleware layers.
- Record estimated cost per provider where pricing data is available.
- Ensure no-op telemetry (disabled) still works — instruments are no-ops, zero overhead.

**Non-Goals**
- Per-key or per-team metrics — future scope.
- Custom Prometheus exposition — OTLP export handles it.
- Dashboard redesign — existing `dashboards/gateway.json` queries match emitted metric names.

## Decisions

1. **Instruments created once in `telemetry::init`, returned alongside tracer/meter.**
   `init` returns `(Tracer, Meter, GatewayInstruments)` where `GatewayInstruments` is a struct holding named counters/histograms. Creating instruments once avoids repeated `meter.u64_counter("...").build()` calls in hot paths.

2. **Metric names follow OTel semantic conventions.**
   - `gateway.requests.total` (counter, u64) — attributes: `provider`, `status`
   - `gateway.tokens.total` (counter, u64) — attributes: `provider`, `token_type` (input/output)
   - `gateway.cost.micros` (counter, u64) — attributes: `provider`
   - `gateway.request.duration` (histogram, f64, milliseconds) — attributes: `provider`
   - `gateway.errors.total` (counter, u64) — attributes: `provider`, `error_type`

3. **Recording happens in existing middleware layers, not new layers.**
   - `ProviderRateLimiter` records `gateway.requests.total` (after routing resolves the provider).
   - `CostMeterLayer` records `gateway.tokens.total`, `gateway.cost.micros` (it already parses usage from bodies).
   - A new `LatencyLayer` (tower layer wrapping the provider call) records `gateway.request.duration`.
   - `AuthValidator` records `gateway.errors.total` on auth failures; provider call errors are recorded by `CostMeterLayer` or the chat handler.

4. **Disabled telemetry = no-op instruments, zero allocation.**
   When `config.enabled = false`, `init` returns `SdkMeterProvider` with no readers. Instruments accept `record()` calls silently with no memory/CPU cost — the existing no-op pattern.

5. **Dashboard queries adjusted to match actual metric names.**
   `dashboards/gateway.json` already exists but may use placeholder names. Task 3.1 verifies and aligns the dashboard panel queries to the actual emitted metric names.

## Risks / Trade-offs

- [Middleware ordering affects which layer records what] → Each metric is recorded in exactly one layer that already has access to the relevant data (provider name, usage, duration). No double-counting by design.
- [Histogram bucket boundaries] → Use OTel SDK defaults (5ms, 10ms, 25ms, 50ms, 100ms, 250ms, 500ms, 1s, 2.5s, 5s, 10s) — suitable for AI provider latency ranges.
- [Cost metric only available when pricing data exists] → `estimate_cost_micros` returns 0 for unknown models; counter still increments with 0, which is correct (no pricing data = no cost to report).

## Migration Plan

1. Define `GatewayInstruments` struct and create instruments in `telemetry::init`.
2. Add recording calls in `ProviderRateLimiter`, `CostMeterLayer`, and a new `LatencyLayer`.
3. Verify `dashboards/gateway.json` queries match emitted metric names.
4. Rollback: revert instrument creation and recording; no-op handles remain.

## Open Questions

None.
