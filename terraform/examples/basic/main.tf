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

# Core server configuration
resource "rust-ai-gateway_config" "main" {
  host    = "0.0.0.0"
  port    = 8080
  workers = 4
}

# Add OpenAI provider
resource "rust-ai-gateway_provider" "openai" {
  name     = "openai"
  api_key  = var.openai_api_key
  base_url = "https://api.openai.com/v1"

  models = [
    "gpt-4o",
    "gpt-4o-mini",
    "gpt-4-turbo",
  ]
}

# Add Anthropic provider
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

# Configure routing
resource "rust-ai-gateway_routing" "main" {
  default_provider   = "openai"
  fallback_providers = ["anthropic"]
}

# Enable cache
resource "rust-ai-gateway_cache" "main" {
  enabled     = true
  backend     = "memory"
  ttl_seconds = 3600
  max_size    = 10000
}

# Rate limit for OpenAI
resource "rust-ai-gateway_rate-limit" "openai" {
  provider_name       = "openai"
  requests_per_minute = 60
  tokens_per_minute   = 100000
}

# Telemetry (disabled by default)
resource "rust-ai-gateway_telemetry" "main" {
  enabled      = false
  service_name = "ai-gateway"
}

# Data source to read current config
data "rust-ai-gateway_config" "current" {}

output "gateway_endpoint" {
  value = "http://${rust-ai-gateway_config.main.host}:${rust-ai-gateway_config.main.port}"
}

output "current_config" {
  value = data.rust-ai-gateway_config.current
}
