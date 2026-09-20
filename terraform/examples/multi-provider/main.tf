terraform {
  required_providers {
    rust-ai-gateway = {
      source  = "tributary-gateway/rust-ai-gateway"
      version = "~> 0.1"
    }
  }
}

provider "rust-ai-gateway" {
  config_path = "gateway.yaml"
}

# Multiple AI providers with different use cases
resource "rust-ai-gateway_provider" "openai" {
  name     = "openai"
  api_key  = var.openai_api_key
  base_url = "https://api.openai.com/v1"

  models = [
    "gpt-4o",
    "gpt-4o-mini",
    "gpt-4-turbo",
    "gpt-4",
    "gpt-3.5-turbo",
  ]
}

resource "rust-ai-gateway_provider" "anthropic" {
  name     = "anthropic"
  api_key  = var.anthropic_api_key
  base_url = "https://api.anthropic.com"

  models = [
    "claude-sonnet-4-20250514",
    "claude-3-5-sonnet-20241022",
    "claude-3-haiku-20240307",
  ]
}

resource "rust-ai-gateway_provider" "azure" {
  name     = "azure-openai"
  api_key  = var.azure_api_key
  base_url = var.azure_endpoint

  models = [
    "gpt-4",
    "gpt-35-turbo",
  ]
}

# Routing with fallbacks
resource "rust-ai-gateway_routing" "production" {
  default_provider   = "openai"
  fallback_providers = ["anthropic", "azure-openai"]
}

# Per-provider rate limits
resource "rust-ai-gateway_rate-limit" "openai" {
  provider_name       = "openai"
  requests_per_minute = 60
  tokens_per_minute   = 100000
}

resource "rust-ai-gateway_rate-limit" "anthropic" {
  provider_name       = "anthropic"
  requests_per_minute = 40
  tokens_per_minute   = 80000
}

# Redis cache for production
resource "rust-ai-gateway_cache" "production" {
  enabled     = true
  backend     = "redis"
  ttl_seconds = 7200
  max_size    = 50000
  pool_size   = 10
  redis_url   = var.redis_url
}

# Telemetry with OTLP
resource "rust-ai-gateway_telemetry" "production" {
  enabled      = true
  service_name = "ai-gateway-production"
}
