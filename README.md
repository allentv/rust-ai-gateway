# Rust AI Gateway

A high-throughput, low-latency proxy for AI provider APIs. Your application talks to one unified endpoint; the gateway handles routing, rate limiting, cost metering, and response caching across OpenAI, Anthropic, and other providers.

**Key capabilities:**

- **Provider abstraction** — unified interface for OpenAI, Anthropic, and custom providers
- **Streaming** — transparent SSE passthrough with no buffering overhead
- **Rate limiting** — per-key and per-provider token bucket limiting via `governor`
- **Cost metering** — track token usage and estimated cost per request, key, and provider
- **Response caching** — deduplicate identical requests with configurable TTL
- **Config** — declarative YAML/TOML configuration with `${ENV_VAR}` substitution
- **Observability** — tracing and OpenTelemetry integration

## Architecture

A Cargo workspace with four crates, each with a clear responsibility:

| Crate | Responsibility |
|-------|----------------|
| `gateway-core` | Domain types, provider trait + implementations (OpenAI, Anthropic), routing, middleware |
| `gateway-api` | Axum HTTP server: chat completions, health/readiness probes |
| `gateway-cli` | CLI for configuration validation and management |
| `gateway-config` | Configuration schema definitions and validation (YAML/TOML/JSON) |

## Getting Started

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) 1.96+ (edition 2024), including Cargo

### Build & Test

```bash
cargo build              # build the workspace
cargo test --workspace   # run all tests
cargo clippy --workspace
cargo fmt
```

### Run

```bash
cargo run --bin gateway-api   # start the API server
cargo run --bin gateway-cli    # CLI config/status tools
```

## Configuration

Configure via YAML or TOML. Environment variables are referenced as `${VAR_NAME}`.

```yaml
server:
  host: "0.0.0.0"
  port: 8080
  workers: 4

providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4
      - gpt-3.5-turbo
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
  anthropic:
    api_key: "${ANTHROPIC_API_KEY}"
    base_url: "https://api.anthropic.com/v1"
    models:
      - claude-3-opus
      - claude-3-sonnet
    rate_limit:
      requests_per_minute: 30

routing:
  default_provider: "openai"
  fallback_providers:
    - anthropic

cache:
  enabled: true
  ttl_seconds: 3600
  max_size: 10000

telemetry:
  enabled: true
  endpoint: "http://localhost:4317"
  service_name: "ai-gateway"
```

## API

### Chat Completions

`POST /v1/chat/completions` — an OpenAI-compatible endpoint:

```json
{
  "model": "gpt-4",
  "messages": [
    { "role": "system", "content": "You are a helpful assistant." },
    { "role": "user", "content": "Hello, world!" }
  ],
  "max_tokens": 1024,
  "temperature": 0.7,
  "stream": false
}
```

Response includes the generated content plus token usage and the routed provider. Set `"stream": true` to receive Server-Sent Events.

### Health & Readiness

```
GET /health   # liveness probe
GET /ready    # readiness probe (checks configured providers)
```

### Errors

Errors return structured responses with appropriate HTTP status codes:

| Error | HTTP Status | Description |
|-------|-------------|-------------|
| `ModelNotSupported` | 400 | Model not supported by the provider |
| `Authentication` | 401 | Invalid or missing API key |
| `ProviderNotFound` | 404 | Requested provider is not configured |
| `Provider` | 502 | Error from upstream provider |
| `Timeout` | 504 | Request to upstream provider timed out |
| `RateLimitExceeded` | 429 | Rate limit exceeded |
| `Configuration` | 500 | Gateway configuration error |

## Documentation

- [`docs/api-reference.md`](docs/api-reference.md) — endpoints, auth, SSE streaming, error mapping
- [`docs/configuration.md`](docs/configuration.md) — schema, env substitution, validation rules
- [`docs/providers.md`](docs/providers.md) — the provider trait and built-in providers
- [CONTRIBUTING.md](CONTRIBUTING.md) — how to contribute and commit
- [`docs/implementation-plan.md`](docs/implementation-plan.md) — original implementation plan
- [`openspec/`](openspec/) — requirements (`specs/`) and active work (`changes/`)

## License

MIT — see the [LICENSE](LICENSE) file.
