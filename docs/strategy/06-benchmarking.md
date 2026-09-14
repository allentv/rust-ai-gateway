# Benchmarking Strategy

## Why Benchmarking Matters

Most AI gateway projects don't publish benchmarks. Concrete performance numbers are:

- **Shareable content** — "X% faster than Y" gets retweeted
- **Credibility proof** — enterprises want to see the numbers
- **Competitive moat** — hard to argue with measured performance
- **Marketing material** — use in blog posts, landing page, launch

## What to Benchmark

### Core Metrics

| Metric | What It Measures | Why It Matters |
|---|---|---|
| **Streaming latency (p50/p99)** | Overhead added to token delivery | Users feel this directly |
| **Throughput (req/sec)** | Concurrent request handling | Enterprise scale requirement |
| **Memory footprint (RSS)** | Resource efficiency | Cost of deployment |
| **Cold start time** | Time to first request | Developer experience |
| **Connection pool efficiency** | Reuse of provider connections | Performance at scale |

### Comparative Metrics

Compare against:

| Competitor | Language | Why Compare |
|---|---|---|
| **LiteLLM** | Python | Most popular OSS gateway |
| **Direct provider call** | N/A | Baseline (no gateway overhead) |
| **Kong** | Lua | Enterprise API gateway |

### Enterprise-Specific Metrics

| Metric | Why It Matters |
|---|---|
| **Concurrent streaming sessions** | How many users can stream simultaneously |
| **Failover latency** | Time to switch providers on outage |
| **Memory per connection** | Cost projection at scale |
| **Startup time** | Kubernetes HPA scaling speed |

## Benchmark Scenarios

### Scenario 1: Streaming Relay

**Setup**: Client → Gateway → OpenAI (GPT-4 streaming)

**Measure**:
- Time from first token at gateway to first token at client
- p50, p95, p99 latency overhead
- Memory usage during active streaming

**Claim**: "Adds Xms p99 overhead to streaming"

### Scenario 2: Concurrent Load

**Setup**: 100-10,000 concurrent streaming requests through gateway

**Measure**:
- Requests/second sustained
- Error rate under load
- Memory scaling
- CPU utilization

**Claim**: "Handles 10,000 concurrent streams on a $20/mo VPS"

### Scenario 3: Multi-Provider Failover

**Setup**: Simulated provider outage, gateway routes to backup

**Measure**:
- Time to detect outage
- Time to failover
- Request success rate during failover

**Claim**: "Sub-second failover between providers"

### Scenario 4: Memory Comparison

**Setup**: Same workload on Gateway vs LiteLLM vs Direct

**Measure**:
- RSS memory at idle
- RSS memory at 1,000 concurrent connections
- Memory growth rate

**Claim**: "50MB RSS vs 500MB for Python alternatives"

## Benchmarking Tools

### Rust-side

- **Criterion** — statistical benchmarking for Rust
- **Tokio Console** — async runtime profiling
- **pprof-rs** — CPU profiling
- **dhat** — heap profiling

### Load Testing

- **wrk** — HTTP benchmarking
- **k6** — load testing (scriptable)
- **vegeta** — HTTP load testing

### Comparison

- Run identical workloads on Gateway vs LiteLLM
- Same hardware, same provider, same prompts
- Measure end-to-end, not just gateway overhead

## Benchmark Output Format

### Landing Page Claims

```
# Performance

## Streaming Latency
- p50: Xms overhead
- p99: Yms overhead
- vs LiteLLM: Z% faster

## Throughput
- 10,000 concurrent streams on a $20/mo VPS
- X req/sec sustained

## Memory
- Y MB RSS at idle
- Z MB RSS at 1,000 connections
- 10x less than Python alternatives
```

### Blog Post Numbers

Publish detailed benchmark methodology + results:

1. Hardware spec
2. Configuration
3. Workload description
4. Raw numbers
5. Comparison table
6. Methodology notes

### README Badges

```markdown
![Benchmark: Streaming Latency](badge-url)
![Benchmark: Throughput](badge-url)
```

## Benchmarking Timeline

| When | What | Deliverable |
|---|---|---|
| Month 1 | Set up benchmark suite | Automated benchmarks |
| Month 1 | Baseline measurements | Raw numbers |
| Month 2 | LiteLLM comparison | Comparison data |
| Month 2 | Enterprise scenarios | Real-world numbers |
| Month 3 | Publish results | Blog post + landing page |
| Ongoing | Regress on each release | CI benchmark pipeline |

## Key Benchmarks to Nail

The three numbers that matter most for marketing:

1. **"Xms p99 overhead"** — proves the gateway isn't a bottleneck
2. **"10,000 concurrent streams on $20/mo VPS"** — proves cost efficiency
3. **"10x less memory than Python"** — proves Rust advantage

These three claims, backed by reproducible benchmarks, are the core of the positioning.
