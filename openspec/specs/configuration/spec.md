# Configuration

## Purpose
Declarative gateway configuration (YAML/TOML/JSON) covering server, providers, routing, cache, telemetry, and metering, with environment variable substitution and startup validation.

## Requirements

### Requirement: Multi-format config loading
- The gateway MUST load configuration from YAML, TOML, and JSON files.
- Format MUST be auto-detected from the file extension.
- Loading MUST resolve `${ENV_VAR}` references to environment variable values; missing variables MUST be reported.

#### Scenario: Load YAML config
- **WHEN** a valid YAML config file is loaded
- **THEN** it parses into `GatewayConfig` successfully

#### Scenario: Load TOML config
- **WHEN** a valid TOML config file is loaded
- **THEN** it parses into `GatewayConfig` successfully

#### Scenario: Format auto-detection
- **WHEN** a config file's format is not specified explicitly
- **THEN** the format is detected from the file extension

#### Scenario: Environment variable substitution
- **WHEN** a config value is `${API_KEY}`
- **THEN** it is replaced with the value of the `API_KEY` environment variable

#### Scenario: Missing environment variable
- **WHEN** a config value references an environment variable that is not set
- **THEN** loading reports an error

### Requirement: Config validation at startup
- The gateway MUST validate configuration at startup, not at request time.
- Validation MUST reject: invalid port (0), empty provider list, missing API keys, missing default provider, missing fallback providers, and zero TTL when cache is enabled.

#### Scenario: Invalid port rejected
- **WHEN** server port is 0
- **THEN** validation fails with an error

#### Scenario: Empty providers rejected
- **WHEN** the providers section is empty
- **THEN** validation fails with an error

#### Scenario: Missing API key rejected
- **WHEN** a provider has no API key configured
- **THEN** validation fails with an error

#### Scenario: Zero cache TTL rejected
- **WHEN** caching is enabled with ttl_seconds of 0
- **THEN** validation fails with an error

### Requirement: Config schema
- The gateway MUST define schema types: `GatewayConfig`, `ServerConfig` (host, port, workers), `ProviderConfig` (name, api_key, base_url, models, rate_limit), `RateLimitConfig` (requests_per_minute, tokens_per_minute), `RoutingConfig` (default_provider, fallback_providers), `CacheConfig` (enabled, ttl_seconds, max_size), `TelemetryConfig`, `MeteringConfig`, and `MetricType`.
- Types MUST implement `Default` where applicable and use serde derives.

#### Scenario: Schema types serialize
- **WHEN** a `GatewayConfig` is serialized or deserialized
- **THEN** all nested sections (server, providers, routing, cache, telemetry, metering) round-trip with serde

### Requirement: Core config wrapper
- `gateway-core` MUST provide `load_config()` and `validate_config()` wrapping `gateway-config`'s loader for use within the core library.

#### Scenario: Core loads and validates config
- **WHEN** a core caller invokes `load_config()` followed by `validate_config()`
- **THEN** the config is loaded from file with env resolution and validated

### Requirement: Default configuration files
- The repository MUST ship `config/default.yaml` (server, providers, routing, cache, telemetry, metering with `${ENV_VAR}` placeholders) and `config/example.yaml` (all options documented with comments, including Google and custom provider examples).

#### Scenario: Default config loads
- **WHEN** `config/default.yaml` is loaded with the referenced environment variables set
- **THEN** it parses and validates successfully

### Requirement: Config hot-reload
- The gateway MUST watch the active config file and reload it when it changes.
- The reloaded config MUST be re-validated before applying; an invalid reloaded config MUST be rejected, leaving the previous config active and logging the failure.
- Runtime state derived from config (rate limiters, cache, auth keys, routing) MUST be rebuilt from the applied reload.

#### Scenario: Config file changed
- **WHEN** the active config file is modified and the new content is valid
- **THEN** the gateway applies the new config and its derived runtime state without restarting

#### Scenario: Invalid reloaded config rejected
- **WHEN** the active config file is modified and the new content fails validation
- **THEN** the gateway keeps the previous config and reports the validation failure