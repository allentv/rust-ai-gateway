# Benchmarking

## Purpose
Define reproducible performance benchmarks for the gateway covering streaming latency, throughput, memory efficiency, and provider failover, with competitive comparisons against LiteLLM and direct provider calls, so performance claims are grounded in measured data and publishable as marketing material.

## Requirements

### Requirement: Streaming latency benchmark
- The gateway MUST provide a benchmark measuring overhead added to token delivery through the gateway vs direct provider call.
- The benchmark MUST measure p50, p95, p99, and p99.9 latency from first token at gateway to first token at client.
- The benchmark MUST use a real or mock OpenAI-compatible provider with controlled response times.
- The benchmark MUST run with 1, 10, 50, and 100 concurrent streaming connections.
- Results MUST be produced by `bench/bench-streaming.sh` using `oha` with `--latency-correction` and `--json` output.

#### Scenario: Streaming latency measured at low concurrency
- **WHEN** the streaming latency benchmark runs with 1 concurrent connection
- **THEN** it reports p50, p95, p99, and p99.9 overhead in microseconds

#### Scenario: Streaming latency measured at high concurrency
- **WHEN** the streaming latency benchmark runs with 100 concurrent connections
- **THEN** it reports p50, p95, p99, and p99.9 overhead in microseconds without degradation beyond 2x single-connection latency

#### Scenario: Streaming latency comparison with direct call
- **WHEN** the benchmark runs against a direct provider call (no gateway)
- **THEN** the gateway overhead is reported as a percentage of total latency

### Requirement: Throughput benchmark
- The gateway MUST provide a benchmark measuring sustained requests per second under concurrent load.
- The benchmark MUST measure requests/second, error rate, p99, and p99.9 latency at [PHONE], 500, 1,000, and 5,000 concurrent connections.
- The benchmark MUST use `oha` for load generation against the HTTP API.
- Results MUST be produced by `bench/bench-throughput.sh` using `oha` with `--json` output.

#### Scenario: Throughput at moderate load
- **WHEN** the throughput benchmark runs with 500 concurrent connections
- **THEN** it reports requests/second with < 1% error rate

#### Scenario: Throughput at high load
- **WHEN** the throughput benchmark runs with 5,000 concurrent connections
- **THEN** it reports requests/second, error rate, p99, and p99.9 latency

#### Scenario: Throughput degrades gracefully
- **WHEN** the throughput benchmark runs beyond capacity
- **THEN** error rate increases linearly (no cliff) and p99.9 latency stays below 3x baseline

### Requirement: Memory footprint benchmark
- The gateway MUST provide a benchmark measuring RSS memory at idle and under load.
- The benchmark MUST measure memory at idle, [PHONE], 500, and [PHONE] concurrent connections.
- The benchmark MUST report memory per connection (RSS / concurrent connections).
- Results MUST be produced by `bench/bench-memory.sh` using `docker stats` and `oha` for load generation.

#### Scenario: Idle memory measured
- **WHEN** the memory benchmark runs at idle (no connections)
- **THEN** RSS is reported in MB

#### Scenario: Memory under load
- **WHEN** the memory benchmark runs with 1,000 concurrent connections
- **THEN** RSS is reported in MB and memory per connection is calculated

#### Scenario: Memory growth is sublinear
- **WHEN** concurrent connections double from 500 to 1,000
- **THEN** memory grows by less than 2x (sublinear scaling)

### Requirement: Failover latency benchmark
- The gateway MUST provide a benchmark measuring time to detect provider outage and route to backup.
- The benchmark MUST simulate provider failure via mock HTTP server returning 503.
- The benchmark MUST measure time from failure detection to successful response from fallback provider.
- Results MUST be published as a Criterion benchmark in `benches/failover.rs`.

#### Scenario: Failover latency measured
- **WHEN** the primary provider returns 503
- **THEN** the gateway routes to fallback and responds within 2x normal latency

#### Scenario: Failover under concurrent load
- **WHEN** 100 concurrent requests hit a failing primary provider
- **THEN** all requests succeed via fallback with no errors and p99.9 failover latency below 500ms

### Requirement: Competitive comparison benchmark
- The gateway MUST provide a comparison benchmark measuring identical workloads against LiteLLM (Python) and direct provider calls.
- The comparison MUST use the same hardware, same provider endpoint, same prompts, and same concurrency levels.
- The comparison MUST measure: requests/second, p99 and p99.9 latency, RSS memory, and startup time.
- Results MUST be produced by `bench/bench-competitive.sh` and formatted for blog post inclusion.
- **DEFERRED**: Competitive comparison vs LiteLLM is deferred to post-launch. Core benchmarks (streaming, throughput, memory, startup) are implemented.

#### Scenario: Gateway vs LiteLLM throughput
- **WHEN** identical workloads run on the gateway and LiteLLM
- **THEN** the gateway achieves higher requests/second with lower p99.9 tail latency

#### Scenario: Gateway vs LiteLLM memory
- **WHEN** identical workloads run on the gateway and LiteLLM
- **THEN** the gateway uses less RSS memory

#### Scenario: Gateway vs direct call overhead
- **WHEN** identical workloads run through the gateway vs direct provider call
- **THEN** gateway p99.9 overhead is below 10% of total request latency

### Requirement: Cold start benchmark
- The gateway MUST provide a benchmark measuring time from process start to first request served.
- The benchmark MUST measure startup time with default config and with 10 configured providers.
- Results MUST be produced by `bench/bench-startup.sh` using health check polling.

#### Scenario: Cold start with minimal config
- **WHEN** the gateway starts with default config
- **THEN** first request is served within 500ms

#### Scenario: Cold start with many providers
- **WHEN** the gateway starts with 10 configured providers
- **THEN** first request is served within 2s

### Requirement: Benchmark CI pipeline
- GitHub Actions MUST run benchmarks on every push to main and on pull requests.
- Benchmark results MUST be stored as artifacts and compared against baseline.
- PRs that degrade performance by more than 10% MUST fail CI with a warning (not blocking merge).
- Benchmark results MUST be comment-anchored on PRs for review.

#### Scenario: Benchmark runs on PR
- **WHEN** a pull request is opened
- **THEN** benchmarks run and results are posted as a PR comment

#### Scenario: Performance regression detected
- **WHEN** a PR degrades streaming latency by more than 10%
- **THEN** CI reports the regression but does not block merge

### Requirement: Reproducible benchmark environment
- The benchmark suite MUST document required hardware specs (CPU, memory, network).
- The benchmark suite MUST provide a `docker-compose.bench.yml` for reproducible runs.
- The benchmark suite MUST use `--release` builds for all measurements.
- The benchmark suite MUST run each scenario 10 times and report median and standard deviation.

#### Scenario: Benchmark documentation exists
- **WHEN** a developer reads the benchmark README
- **THEN** hardware requirements, setup steps, and interpretation guide are available

#### Scenario: Benchmark is reproducible
- **WHEN** `docker compose -f docker-compose.bench.yml up` runs on the same hardware
- **THEN** results vary by less than 5% across runs

## Benchmark Marketing Claims

The following claims MUST be backed by measured data from this benchmark suite:

| Claim | Minimum Evidence |
|---|---|
| "Xms p99 / Yms p99.9 streaming overhead" | Streaming latency benchmark at 100 concurrent connections |
| "10,000 concurrent streams on $20/mo VPS" | Throughput benchmark on documented hardware |
| "10x less memory than Python" | Memory benchmark comparison with LiteLLM |
| "Sub-second failover" | Failover latency benchmark |
| "50x faster startup than Python" | Cold start benchmark comparison with LiteLLM |

Claims MUST NOT be published without corresponding benchmark data. Updated claims MUST be re-measured before each release.

## Benchmark Harness

The benchmark harness consists of the following components:

| Component | Location | Purpose |
|---|---|---|
| Mock provider | `crates/mock-provider/` | OpenAI-compatible server with controlled response times, failure rates, and token delays |
| Mock provider Dockerfile | `crates/mock-provider/Dockerfile` | Container build for the mock provider |
| Docker Compose stack | `docker-compose.bench.yml` | Reproducible benchmark environment: mock provider + gateway + bench runner |
| Gateway config | `config/bench.yaml` | Pre-configured gateway routing to mock provider |
| Benchmark README | `bench/README.md` | Hardware requirements, setup steps, and interpretation guide |
| Run all benchmarks | `bench/run-all.sh` | Runs all benchmark scripts sequentially, saves results |
| Streaming latency | `bench/bench-streaming.sh` | Measures p50/p95/p99/p99.9 latency at 1/10/50/100 concurrency |
| Throughput | `bench/bench-throughput.sh` | Measures req/s at [PHONE]/500/1000/5000 concurrency |
| Memory footprint | `bench/bench-memory.sh` | Measures RSS at idle and under load |
| Cold start | `bench/bench-startup.sh` | Measures time from start to first request |
| Load generator | oha (installed in bench-runner) | Rust-native HTTP load generator with percentile reporting |

### Mock Provider Configuration

The mock provider (`crates/mock-provider/`) is configurable via environment variables:

| Variable | Default | Description |
|---|---|---|
| `MOCK_TOKEN_DELAY_US` | `50` | Microseconds delay per token (simulates generation time) |
| `MOCK_FAILURE_RATE` | `0.0` | Probability of 503 responses (0.0 - 1.0) for failover testing |
| `MOCK_RESPONSE_TEXT` | (lorem) | Fixed response text |
| `MOCK_PORT` | `8081` | Listen port |

### Running Benchmarks

```bash
# Start the stack
docker compose -f docker-compose.bench.yml up -d

# Run all benchmarks
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/run-all.sh

# Or run individual benchmarks
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-streaming.sh
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-throughput.sh
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-memory.sh
docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-startup.sh

# Tear down
docker compose -f docker-compose.bench.yml down
```

See `bench/README.md` for full instructions including all benchmark scenarios, interpretation guidelines, and pitfall avoidance.

## Non-Goals
- This spec does not cover application-level benchmarks (prompt quality, model accuracy).
- This spec does not cover provider-specific benchmarks (OpenAI vs Anthropic latency).
- This spec does not cover stress testing beyond throughput limits (see production-readiness).
