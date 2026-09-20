## 1. Instrument creation

- [x] 1.1 Define metric constants and create counters/histograms from the meter returned by `telemetry::init`, and verify they are constructed without error when telemetry is disabled.

## 2. Recording

- [x] 2.1 Record request count per provider in the rate-limit/cost-meter middleware, and verify a unit test observes the counter increment for a handled request.
- [x] 2.2 Record token usage and estimated cost per provider from the cost-meter layer, and verify usage/cost are attributed to the right provider in tests.
- [x] 2.3 Record latency per provider (histogram) around the provider call, and verify a test observes a latency record in range.
- [x] 2.4 Record error rate per provider (counter only on errors), and verify an erroring path increments it.

## 3. Dashboards

- [x] 3.1 Confirm `dashboards/gateway.json` queries match the emitted metric names, adjusting as needed, and verify it loads in Grafana.
- [x] 3.2 Verify `cargo test --workspace` passes and telemetry still no-ops when disabled.