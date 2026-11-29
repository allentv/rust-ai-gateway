# Benchmark Suite — Tributary Gateway

Reproducible performance benchmarks for the gateway. All benchmarks run against a mock provider to eliminate external variability.

## Hardware Requirements

- CPU: 4+ cores (recommended: 8+ for high-concurrency tests)
- RAM: 8GB minimum, 16GB recommended
- Network: localhost only (no external calls)

## Quick Start

```bash
# Start the benchmark stack
docker compose -f docker-compose.bench.yml up -d

# Run all benchmarks
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/run-all.sh

# Or run individual benchmarks
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-streaming.sh
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-throughput.sh
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-memory.sh

# Tear down
docker compose -f docker-compose.bench.yml down
```

## Benchmarks

### Streaming Latency (`bench-streaming.sh`)
Measures time-to-first-token and per-token delivery latency through the gateway.
- Concurrency levels: 1, 10, 50, 100
- Reports: p50, p95, p99, p99.9 latency
- Tool: `oha` with `--latency-correction`

### Throughput (`bench-throughput.sh`)
Measures sustained requests per second under concurrent load.
- Concurrency levels: 100, 500, 1000, 5000
- Reports: req/s, error rate, p99, p99.9 latency
- Tool: `oha`

### Memory (`bench-memory.sh`)
Measures RSS memory at idle and under load.
- Concurrency levels: 0 (idle), 100, 500, 1000
- Reports: RSS in MB, memory per connection
- Tool: `/proc/<pid>/status` (VmRSS)

### Cold Start (`bench-startup.sh`)
Measures time from process start to first request served.
- Reports: startup time in ms
- Tool: `time` + health check loop

## Interpreting Results

- **Streaming latency**: Gateway overhead should be < 10% of total latency
- **Throughput**: Should scale linearly up to CPU core count, then plateau
- **Memory**: Growth should be sublinear (doubling connections < 2x memory)
- **Cold start**: Should be < 500ms with default config

## Configuration

Environment variables for the mock provider:

| Variable | Default | Description |
|---|---|---|
| `MOCK_TOKEN_DELAY_US` | `50` | Microseconds per token (simulates generation) |
| `MOCK_FAILURE_RATE` | `0.0` | Probability of 503 (for failover testing) |

## Adding New Benchmarks

1. Create `bench/bench-<name>.sh`
2. Add it to `bench/run-all.sh`
3. Document in this README
