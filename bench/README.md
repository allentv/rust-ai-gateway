# Benchmarking Harness

Reproducible benchmarking setup for the Rust AI Gateway.

## Quick Start

```bash
# Run the full benchmark suite
./bench/run.sh

# Run with custom parameters
CONCURRENCY=1000 DURATION=30s ./bench/run.sh
```

## Architecture

```
┌─────────────────┐     ┌──────────────────┐     ┌─────────────────┐
│  Load Generator  │────▶│  AI Gateway      │────▶│  Mock Provider  │
│  (oha / wrk2)   │     │  (port 8080)     │     │  (port 8081)    │
└─────────────────┘     └──────────────────┘     └─────────────────┘
```

- **Mock Provider**: OpenAI-compatible server with controlled response times, failure rates, and token delays
- **AI Gateway**: The gateway under test, routing to the mock provider
- **Load Generator**: oha (Rust-native) for percentile reporting, wrk2 for fixed-rate testing

## Components

### Mock Provider

Located at `crates/mock-provider/`. Configurable via environment variables:

| Variable | Default | Description |
|---|---|---|
| `MOCK_TOKEN_DELAY_US` | `50` | Microseconds delay per token (simulates generation time) |
| `MOCK_FAILURE_RATE` | `0.0` | Probability of 503 responses (0.0 - 1.0) |
| `MOCK_RESPONSE_TEXT` | (lorem) | Fixed response text |
| `MOCK_PORT` | `8081` | Listen port |

### Docker Compose Stack

`docker-compose.bench.yml` runs:

1. `mock-provider` — port 8081
2. `gateway` — port 8080, configured to route to mock-provider
3. `bench-runner` — oha load generator (run manually after stack is up)

```bash
# Start the stack
docker compose -f docker-compose.bench.yml up -d

# Run load test
docker compose -f docker-compose.bench.yml run --rm bench-runner \
  oha -c 500 -n 10000 --latency-correction \
  -m POST -t application/json \
  -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":false}' \
  http://gateway:8080/v1/chat/completions

# Tear down
docker compose -f docker-compose.bench.yml down
```

## Benchmark Scenarios

### Streaming Latency

Measures p50/p95/p99/p99.9 overhead of token delivery through the gateway.

```bash
# Direct call (baseline)
oha -c 1 -n 100 --latency-correction \
  -m POST -t application/json \
  -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":true}' \
  http://localhost:8081/v1/chat/completions

# Through gateway
oha -c 1 -n 100 --latency-correction \
  -m POST -t application/json \
  -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":true}' \
  http://localhost:8080/v1/chat/completions
```

### Throughput Under Load

Measures sustained req/sec at varying concurrency levels.

```bash
for CONCURRENCY in 100 500 1000 5000; do
  echo "=== Concurrency: $CONCURRENCY ==="
  oha -c $CONCURRENCY -n $((CONCURRENCY * 20)) --latency-correction \
    -m POST -t application/json \
    -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":false}' \
    http://localhost:8080/v1/chat/completions
done
```

### Failover Latency

Measures time to detect failure and route to fallback.

```bash
# Start primary with 100% failure rate
MOCK_FAILURE_RATE=1.0 docker compose -f docker-compose.bench.yml up mock-provider

# Measure failover to fallback
oha -c 100 -n 1000 --latency-correction \
  -m POST -t application/json \
  -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":false}' \
  http://localhost:8080/v1/chat/completions
```

### Memory Footprint

Measures RSS at idle and under load.

```bash
# Idle memory
docker stats --no-stream gateway

# Memory under load (run in background)
oha -c 1000 -n 50000 --latency-correction \
  -m POST -t application/json \
  -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":false}' \
  http://localhost:8080/v1/chat/completions &

# Watch memory during load
docker stats --no-stream gateway
```

## Interpreting Results

### What the numbers mean

| Metric | Good | Great | Exceptional |
|---|---|---|---|
| p50 overhead | < 5ms | < 2ms | < 1ms |
| p99 overhead | < 20ms | < 10ms | < 5ms |
| p99.9 overhead | < 50ms | < 25ms | < 10ms |
| Throughput (100c) | > 1,000 req/s | > 5,000 req/s | > 10,000 req/s |
| Memory per connection | < 10KB | < 5KB | < 1KB |
| Startup time | < 2s | < 500ms | < 100ms |

### Pitfalls to avoid

Adapted from [rpxy bench README](https://github.com/junkurihara/rust-rpxy/tree/main/bench):

- **Bare metal over VM**: Docker Desktop on macOS adds significant overhead
- **Generator bottleneck**: If two different configs show identical throughput, the generator is the ceiling
- **Pin cores**: Bind gateway and load generator to disjoint physical cores
- **Multiple runs**: Run each scenario 10+ times, report median + stddev
- **Control environment**: No other heavy processes during benchmarks

## CI Integration

Benchmarks run on every PR via GitHub Actions. Results are posted as PR comments.

See `.github/workflows/benchmark.yml` for the CI configuration.
