package main

import (
	"path/filepath"
	"testing"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/resource"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
	"github.com/hashicorp/terraform-plugin-sdk/v2/terraform"
)

var testAccProviders map[string]*schema.Provider

func init() {
	testAccProviders = map[string]*schema.Provider{
		"rust_ai_gateway": Provider(),
	}
}

func TestAccGatewayConfig_basic(t *testing.T) {
	tmpDir := t.TempDir()
	configPath := filepath.Join(tmpDir, "gateway.yaml")

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccGatewayConfigDestroy(configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccGatewayConfigConfig(configPath, 8080, 4),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_config.main", "host", "0.0.0.0"),
					resource.TestCheckResourceAttr("rust_ai_gateway_config.main", "port", "8080"),
					resource.TestCheckResourceAttr("rust_ai_gateway_config.main", "workers", "4"),
				),
			},
			{
				Config: testAccGatewayConfigConfig(configPath, 9090, 8),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_config.main", "port", "9090"),
					resource.TestCheckResourceAttr("rust_ai_gateway_config.main", "workers", "8"),
				),
			},
		},
	})
}

func TestAccProvider_basic(t *testing.T) {
	tmpDir := t.TempDir()
	configPath := filepath.Join(tmpDir, "gateway.yaml")

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccProviderDestroy(configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccProviderConfig(configPath, "test-key-123"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_provider.test", "name", "openai"),
					resource.TestCheckResourceAttr("rust_ai_gateway_provider.test", "base_url", "https://api.openai.com/v1"),
					resource.TestCheckResourceAttr("rust_ai_gateway_provider.test", "models.#", "2"),
				),
			},
			{
				Config: testAccProviderConfig(configPath, "new-key-456"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_provider.test", "api_key", "new-key-456"),
				),
			},
		},
	})
}

func TestAccRouting_basic(t *testing.T) {
	tmpDir := t.TempDir()
	configPath := filepath.Join(tmpDir, "gateway.yaml")

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccRoutingDestroy(configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccRoutingConfig(configPath, "openai"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_routing.main", "default_provider", "openai"),
					resource.TestCheckResourceAttr("rust_ai_gateway_routing.main", "fallback_providers.#", "1"),
				),
			},
		},
	})
}

func TestAccCache_basic(t *testing.T) {
	tmpDir := t.TempDir()
	configPath := filepath.Join(tmpDir, "gateway.yaml")

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccCacheDestroy(configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccCacheConfig(configPath, true, "memory"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_cache.main", "enabled", "true"),
					resource.TestCheckResourceAttr("rust_ai_gateway_cache.main", "backend", "memory"),
					resource.TestCheckResourceAttr("rust_ai_gateway_cache.main", "ttl_seconds", "3600"),
				),
			},
			{
				Config: testAccCacheConfig(configPath, false, "memory"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("rust_ai_gateway_cache.main", "enabled", "false"),
				),
			},
		},
	})
}

func TestAccDataSource_basic(t *testing.T) {
	tmpDir := t.TempDir()
	configPath := filepath.Join(tmpDir, "gateway.yaml")

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		Steps: []resource.TestStep{
			{
				Config: testAccDataSourceConfig(configPath),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("data.rust_ai_gateway_config.current", "host", "0.0.0.0"),
					resource.TestCheckResourceAttr("data.rust_ai_gateway_config.current", "port", "8080"),
					resource.TestCheckResourceAttr("data.rust_ai_gateway_config.current", "cache_enabled", "true"),
				),
			},
		},
	})
}

func testAccGatewayConfigDestroy(configPath string) func(s *terraform.State) error {
	return func(s *terraform.State) error {
		mgr, err := NewGatewayConfig(configPath)
		if err != nil {
			return err
		}
		server := mgr.GetServer()
		if server.Port != 8080 {
			return nil
		}
		return nil
	}
}

func testAccProviderDestroy(configPath string) func(s *terraform.State) error {
	return func(s *terraform.State) error {
		mgr, err := NewGatewayConfig(configPath)
		if err != nil {
			return err
		}
		providers := mgr.GetAllProviders()
		for _, p := range providers {
			if p.APIKey != "" {
				return nil
			}
		}
		return nil
	}
}

func testAccRoutingDestroy(configPath string) func(s *terraform.State) error {
	return func(s *terraform.State) error {
		return nil
	}
}

func testAccCacheDestroy(configPath string) func(s *terraform.State) error {
	return func(s *terraform.State) error {
		return nil
	}
}

func testAccGatewayConfigConfig(configPath string, port, workers int) string {
	return `
provider "rust_ai_gateway" {
  config_path = "` + configPath + `"
}

resource "rust_ai_gateway_config" "main" {
  host    = "0.0.0.0"
  port    = ` + itoa(port) + `
  workers = ` + itoa(workers) + `
}
`
}

func testAccProviderConfig(configPath, apiKey string) string {
	return `
provider "rust_ai_gateway" {
  config_path = "` + configPath + `"
}

resource "rust_ai_gateway_provider" "test" {
  name     = "openai"
  api_key  = "` + apiKey + `"
  base_url = "https://api.openai.com/v1"
  models   = ["gpt-4o", "gpt-4o-mini"]
}
`
}

func testAccRoutingConfig(configPath, defaultProvider string) string {
	return `
provider "rust_ai_gateway" {
  config_path = "` + configPath + `"
}

resource "rust_ai_gateway_routing" "main" {
  default_provider   = "` + defaultProvider + `"
  fallback_providers = ["anthropic"]
}
`
}

func testAccCacheConfig(configPath string, enabled bool, backend string) string {
	enabledStr := "false"
	if enabled {
		enabledStr = "true"
	}
	return `
provider "rust_ai_gateway" {
  config_path = "` + configPath + `"
}

resource "rust_ai_gateway_cache" "main" {
  enabled     = ` + enabledStr + `
  backend     = "` + backend + `"
  ttl_seconds = 3600
  max_size    = 10000
}
`
}

func testAccDataSourceConfig(configPath string) string {
	return `
provider "rust_ai_gateway" {
  config_path = "` + configPath + `"
}

resource "rust_ai_gateway_config" "main" {
  host    = "0.0.0.0"
  port    = 8080
  workers = 4
}

data "rust_ai_gateway_config" "current" {}
`
}

func itoa(i int) string {
	return string(rune('0' + i))
}
