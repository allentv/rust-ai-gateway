# Configuration

The gateway is configured declaratively. Config schemas and validation live in `crates/gateway-config/` (see `src/schema/` and `src/validation/mod.rs`). Behavior is governed by the [configuration spec](../openspec/specs/configuration/spec.md).

## Formats and loading

Configuration files are loaded by file extension:

| Extension  | Format |
|------------|--------|
| `.yaml` / `.yml` | [YAML](https://yaml.org/) |
| `.toml` | [TOML](https://toml.io/) |
| `.json` | [JSON](https://www.json.org/) |

Any other extension (or none) is rejected with a validation error.

The API server reads the config path passed via `--config` (default `config/default.yaml`):

```bash
cargo run --bin gateway-api -- --config config/default.yaml
```

### Environment variable substitution

Any value may reference an environment variable with the `${VAR_NAME}` syntax. The `resolve_env_vars` step replaces these patterns with their environment values before parsing. A missing variable is reported as an `EnvVarMissing` config error.

```yaml
providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
```

## Startup validation

Configuration is validated at load time (never at request time). The gateway refuses to start on any of these errors (`validate` in `crates/gateway-config/src/validation/mod.rs`):

- `server.port` must be **non-zero**.
- At least one provider must be configured (`providers` must not be empty).
- Every provider must have a **non-empty `api_key`** and **non-empty `base_url`**.
- `routing.default_provider` must name a configured provider.
- Every `routing.fallback_providers` entry must name a configured provider.
- When `cache.enabled` is `true`, `cache.ttl_seconds` must be **non-zero**.

The CLI validates a file with:

```bash
cargo run --bin gateway-cli -- config validate <path>
```

## Reference

The full schema in `crates/gateway-config/src/schema/`:

```yaml
server:
  host: "0.0.0.0"        # Bind address          (default: "0.0.0.0")
  port: 8080              # Listening port        (default: 8080)
  workers: 4              # Worker threads        (default: CPU count or 4)

providers:
  <name>:                 # Provider name used for routing
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    models:               # Optional list of supported model ids
      - gpt-4o
    rate_limit:           # Optional per-provider rate limiting
      requests_per_minute: 60
      tokens_per_minute: 100000

routing:
  default_provider: "openai"
  fallback_providers:
    - anthropic

cache:
  enabled: true           # (default: true)
  ttl_seconds: 3600       # Cache TTL in seconds  (default: 3600)
  max_size: 10000         # Max cache entries     (default: 10000)

telemetry:
  enabled: false          # Enable OTLP export    (default: false)
  endpoint: "http://localhost:4317"   # Optional OTLP endpoint
  service_name: "ai-gateway"          # (default: "ai-gateway")

metering:
  enabled: false          # (default: false)
  metrics:                # Optional metric types
    - request_count
    - token_usage
    - cost_estimate

auth:
  api_keys: []            # Accepted keys; empty = open mode (default: [])
  required: false         # Reject requests without a key (default: false)
  rate_limit:             # Optional per-key rate limiting
    requests_per_minute: 60
```

### `server`

| Field     | Type     | Default               | Description |
|-----------|----------|-----------------------|-------------|
| `host`    | `string` | `"0.0.0.0"`           | Bind address for the HTTP server. |
| `port`    | `u16`    | `8080`                | Listening port. Must be non-zero. |
| `workers` | `usize`  | CPU count or `4`      | Number of worker threads. |

### `providers`

A map of provider name → `ProviderConfig`. Adding a provider here does the following:

| Field        | Type                              | Description |
|--------------|-----------------------------------|-------------|
| `api_key`    | `string`                          | Provider API key. Must be non-empty. Use `${ENV_VAR}`. |
| `base_url`   | `string`                          | Provider base URL. Must be non-empty. |
| `models`     | `string[]`                        | Supported model identifiers. |
| `rate_limit` | `RateLimitConfig` (optional)      | Per-provider rate limiting; absence means unlimited. |
| `deployment` | `string?`                         | Azure OpenAI deployment name. |
| `api_version`| `string?`                         | Azure OpenAI API version (e.g., `"2024-02-15-preview"`). |
| `project`    | `string?`                         | Google Vertex AI project ID. |
| `location`   | `string?`                         | Google Vertex AI region (e.g., `"us-central1"`). |
| `access_key` | `string?`                         | AWS Bedrock access key. |
| `secret_key` | `string?`                         | AWS Bedrock secret key. |
| `region`     | `string?`                         | AWS Bedrock region (e.g., `"us-east-1"`). |

`RateLimitConfig`:

| Field                 | Type       | Description |
|-----------------------|------------|-------------|
| `requests_per_minute` | `u32?`     | Max requests per minute. |
| `tokens_per_minute`   | `u32?`     | Max tokens per minute. |

### `routing`

| Field               | Type       | Description |
|---------------------|------------|-------------|
| `default_provider`  | `string`   | Provider used when none is requested. Must be configured. |
| `fallback_providers`| `string[]` | Providers tried in order when the default fails. Each must be configured. |

### `cache`

| Field         | Type    | Default | Description |
|---------------|---------|---------|-------------|
| `enabled`     | `bool`  | `true`  | Enable response caching. |
| `ttl_seconds` | `u64`   | `3600`  | Cache time-to-live in seconds. Must be non-zero when `enabled`. |
| `max_size`    | `u64`   | `10000` | Maximum number of cached entries. |

### `telemetry`

| Field          | Type            | Default       | Description |
|----------------|-----------------|---------------|-------------|
| `enabled`      | `bool`          | `false`       | Enable OpenTelemetry export. |
| `endpoint`     | `string?`       | `None`        | OTLP endpoint URL (optional). |
| `service_name` | `string`        | `"ai-gateway"`| Service name for traces and metrics. |

### `metering`

| Field     | Type       | Default | Description |
|-----------|------------|---------|-------------|
| `enabled` | `bool`     | `false` | Enable cost/token metering. |
| `metrics` | `MetricType[]` | `[]` | Metrics to collect. |

`MetricType` values (snake_case):

| Value         | Description |
|---------------|-------------|
| `request_count` | Count requests. |
| `token_usage`   | Track token usage. |
| `cost_estimate` | Estimate cost per request. |

### `auth`

| Field        | Type                           | Default | Description |
|--------------|--------------------------------|---------|-------------|
| `api_keys`   | `string[]`                     | `[]`    | Accepted API keys for incoming requests. **Empty = open mode** (any key accepted). |
| `required`   | `bool`                         | `false` | Reject requests without a key when `true`. |
| `rate_limit` | `RateLimitConfig` (optional)   | `None`  | Optional per-key request rate limit. |

## Provided config files

- **`config/default.yaml`** — the config loaded by default by both `gateway-api` and `gateway-cli status`. Contains `openai` and `anthropic` providers, default routing to `openai` with `anthropic` fallback, caching enabled, and telemetry/metering/auth disabled (open mode).
- **`config/example.yaml`** — a fully commented reference demonstrating every option, including `google` and a commented-out custom OpenAI-compatible (Ollama-style) provider.

## CLI

The CLI (`crates/gateway-cli`) provides config inspection:

```bash
# Validate a config file (loads with env substitution, runs validation)
gateway-cli config validate <path>

# Show the parsed config serialized as YAML
gateway-cli config show <path>

# Show gateway status and configured providers (loads config/default.yaml)
gateway-cli status
```

See the [CLI spec](../openspec/specs/cli/spec.md) for the full CLI behavior.