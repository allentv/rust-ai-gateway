terraform {
  required_providers {
    tributary = {
      source  = "tributary-gateway/tributary"
      version = "~> 0.1"
    }
  }
}

provider "tributary" {
  config_path = "gateway.yaml"
}

# Multiple AI providers with different use cases
resource "tributary_provider" "openai" {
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

resource "tributary_provider" "anthropic" {
  name     = "anthropic"
  api_key  = var.anthropic_api_key
  base_url = "https://api.anthropic.com"

  models = [
    "claude-sonnet-4-20250514",
    "claude-3-5-sonnet-20241022",
    "claude-3-haiku-20240307",
  ]
}

resource "tributary_provider" "azure" {
  name     = "azure-openai"
  api_key  = var.azure_api_key
  base_url = var.azure_endpoint

  models = [
    "gpt-4",
    "gpt-35-turbo",
  ]
}

# Routing with fallbacks
resource "tributary_routing" "production" {
  default_provider   = "openai"
  fallback_providers = ["anthropic", "azure-openai"]
}

# Per-provider rate limits
resource "tributary_rate_limit" "openai" {
  provider_name       = "openai"
  requests_per_minute = 60
  tokens_per_minute   = 100000
}

resource "tributary_rate_limit" "anthropic" {
  provider_name       = "anthropic"
  requests_per_minute = 40
  tokens_per_minute   = 80000
}

# Redis cache for production
resource "tributary_cache" "production" {
  enabled     = true
  backend     = "redis"
  ttl_seconds = 7200
  max_size    = 50000
  pool_size   = 10
  redis_url   = var.redis_url
}

# Telemetry with OTLP
resource "tributary_telemetry" "production" {
  enabled      = true
  service_name = "ai-gateway-production"
}
