# Terraform Provider for Tributary

A Terraform provider for managing [Tributary](https://github.com/tributary-gateway/tributary) AI Gateway configuration.

## Features

- **Server Configuration**: Manage host, port, and worker settings
- **Provider Management**: Add and configure AI providers (OpenAI, Anthropic, Azure, etc.)
- **Routing Rules**: Configure default and fallback providers
- **Cache Settings**: Enable/disable caching with memory or Redis backends
- **Rate Limiting**: Set per-provider rate limits
- **Telemetry**: Configure observability settings

## Installation

### From Source

```bash
go build -o terraform-provider-tributary
```

### Using Terraform Registry

```hcl
terraform {
  required_providers {
    tributary = {
      source  = "tributary-gateway/tributary"
      version = "~> 0.1"
    }
  }
}
```

## Usage

### Provider Configuration

```hcl
provider "tributary" {
  config_path = "gateway.yaml"
}
```

### Basic Example

```hcl
# Server configuration
resource "tributary_config" "main" {
  host    = "0.0.0.0"
  port    = 8080
  workers = 4
}

# Add OpenAI provider
resource "tributary_provider" "openai" {
  name     = "openai"
  api_key  = var.openai_api_key
  base_url = "https://api.openai.com/v1"

  models = [
    "gpt-4o",
    "gpt-4o-mini",
    "gpt-4-turbo",
  ]
}

# Configure routing
resource "tributary_routing" "main" {
  default_provider   = "openai"
  fallback_providers = ["anthropic"]
}

# Enable cache
resource "tributary_cache" "main" {
  enabled     = true
  backend     = "memory"
  ttl_seconds = 3600
  max_size    = 10000
}

# Rate limit for OpenAI
resource "tributary_rate_limit" "openai" {
  provider_name       = "openai"
  requests_per_minute = 60
  tokens_per_minute   = 100000
}

# Telemetry
resource "tributary_telemetry" "main" {
  enabled      = false
  service_name = "ai-gateway"
}

# Read current config
data "tributary_config" "current" {}

output "gateway_endpoint" {
  value = "http://${tributary_config.main.host}:${tributary_config.main.port}"
}
```

## Resources

| Resource | Description |
|----------|-------------|
| `tributary_config` | Core server configuration (host, port, workers) |
| `tributary_provider` | AI provider settings (API keys, models) |
| `tributary_routing` | Routing rules (default/fallback providers) |
| `tributary_cache` | Cache configuration (memory/Redis) |
| `tributary_rate_limit` | Per-provider rate limits |
| `tributary_telemetry` | Telemetry/observability settings |

## Data Sources

| Data Source | Description |
|-------------|-------------|
| `tributary_config` | Read current gateway configuration |

## Development

### Prerequisites

- Go 1.21+
- Terraform 1.0+

### Building

```bash
go build -o terraform-provider-tributary
```

### Testing

```bash
go test -v ./...
```

### Local Development

1. Build the provider:
   ```bash
   go build -o terraform-provider-tributary
   ```

2. Create a `dev.tfrc` file:
   ```hcl
   provider_installation {
     dev_overrides {
       "tributary-gateway/tributary" = "/path/to/binary"
     }
   }
   ```

3. Use the dev binary:
   ```bash
   export TF_CLI_CONFIG_FILE=dev.tfrc
   terraform init
   terraform apply
   ```

## License

BSL 1.1 (Business Source License) - See [LICENSE](../../LICENSE) for details.
