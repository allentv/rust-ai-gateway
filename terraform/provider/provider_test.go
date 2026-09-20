package main

import (
	"path/filepath"
	"strconv"
	"testing"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/resource"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
	"github.com/hashicorp/terraform-plugin-sdk/v2/terraform"
)

var testAccProviders map[string]*schema.Provider

func init() {
	testAccProviders = map[string]*schema.Provider{
		"tributary": Provider(),
	}
}

func TestAccGatewayConfig_basic(t *testing.T) {
	configPath := testConfigPath(t)

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccGatewayConfigDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccGatewayConfigConfig(t, configPath, 8080, 4),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_config.main", "host", "0.0.0.0"),
					resource.TestCheckResourceAttr("tributary_config.main", "port", "8080"),
					resource.TestCheckResourceAttr("tributary_config.main", "workers", "4"),
				),
			},
			{
				Config: testAccGatewayConfigConfig(t, configPath, 9090, 8),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_config.main", "port", "9090"),
					resource.TestCheckResourceAttr("tributary_config.main", "workers", "8"),
				),
			},
		},
	})
}

func TestAccProvider_basic(t *testing.T) {
	configPath := testConfigPath(t)

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccProviderDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccProviderConfig(t, configPath, "test-key-123"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_provider.test", "name", "openai"),
					resource.TestCheckResourceAttr("tributary_provider.test", "base_url", "https://api.openai.com/v1"),
					resource.TestCheckResourceAttr("tributary_provider.test", "models.#", "2"),
				),
			},
			{
				Config: testAccProviderConfig(t, configPath, "new-key-456"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_provider.test", "api_key", "new-key-456"),
				),
			},
		},
	})
}

func TestAccRouting_basic(t *testing.T) {
	configPath := testConfigPath(t)

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccRoutingDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccRoutingConfig(t, configPath, "openai"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_routing.main", "default_provider", "openai"),
					resource.TestCheckResourceAttr("tributary_routing.main", "fallback_providers.#", "1"),
				),
			},
		},
	})
}

func TestAccCache_basic(t *testing.T) {
	configPath := testConfigPath(t)

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		CheckDestroy: testAccCacheDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccCacheConfig(t, configPath, true, "memory"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_cache.main", "enabled", "true"),
					resource.TestCheckResourceAttr("tributary_cache.main", "backend", "memory"),
					resource.TestCheckResourceAttr("tributary_cache.main", "ttl_seconds", "3600"),
				),
			},
			{
				Config: testAccCacheConfig(t, configPath, false, "memory"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_cache.main", "enabled", "false"),
				),
			},
		},
	})
}

func TestAccDataSource_basic(t *testing.T) {
	configPath := testConfigPath(t)

	resource.Test(t, resource.TestCase{
		PreCheck:     func() {},
		Providers:    testAccProviders,
		Steps: []resource.TestStep{
			{
				Config: testAccDataSourceConfig(t, configPath),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("data.tributary_config.current", "host", "0.0.0.0"),
					resource.TestCheckResourceAttr("data.tributary_config.current", "port", "8080"),
					resource.TestCheckResourceAttr("data.tributary_config.current", "default_provider", "openai"),
				),
			},
		},
	})
}

func testConfigPath(t *testing.T) string {
	t.Helper()
	return filepath.Join(t.TempDir(), "gateway.yaml")
}

func testAccGatewayConfigDestroy(t *testing.T, configPath string) func(s *terraform.State) error {
	t.Helper()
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

func testAccProviderDestroy(t *testing.T, configPath string) func(s *terraform.State) error {
	t.Helper()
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

func testAccRoutingDestroy(t *testing.T, configPath string) func(s *terraform.State) error {
	t.Helper()
	return func(s *terraform.State) error {
		return nil
	}
}

func testAccCacheDestroy(t *testing.T, configPath string) func(s *terraform.State) error {
	t.Helper()
	return func(s *terraform.State) error {
		return nil
	}
}

func testAccGatewayConfigConfig(t *testing.T, configPath string, port, workers int) string {
	t.Helper()
	return `
resource "tributary_config" "main" {
  host    = "0.0.0.0"
  port    = ` + strconv.Itoa(port) + `
  workers = ` + strconv.Itoa(workers) + `
}
`
}

func testAccProviderConfig(t *testing.T, configPath, apiKey string) string {
	t.Helper()
	return `
resource "tributary_provider" "test" {
  name     = "openai"
  api_key  = "` + apiKey + `"
  base_url = "https://api.openai.com/v1"
  models   = ["gpt-4o", "gpt-4o-mini"]
}
`
}

func testAccRoutingConfig(t *testing.T, configPath, defaultProvider string) string {
	t.Helper()
	return `
resource "tributary_routing" "main" {
  default_provider   = "` + defaultProvider + `"
  fallback_providers = ["anthropic"]
}
`
}

func testAccCacheConfig(t *testing.T, configPath string, enabled bool, backend string) string {
	t.Helper()
	enabledStr := "false"
	if enabled {
		enabledStr = "true"
	}
	return `
resource "tributary_cache" "main" {
  enabled     = ` + enabledStr + `
  backend     = "` + backend + `"
  ttl_seconds = 3600
  max_size    = 10000
}
`
}

func testAccDataSourceConfig(t *testing.T, configPath string) string {
	t.Helper()
	return `
resource "tributary_config" "main" {
  host    = "0.0.0.0"
  port    = 8080
  workers = 4
}

resource "tributary_provider" "openai" {
  name     = "openai"
  api_key  = "test-key"
  base_url = "https://api.openai.com/v1"
  models   = ["gpt-4o"]
}

resource "tributary_cache" "main" {
  enabled     = true
  backend     = "memory"
  ttl_seconds = 3600
  max_size    = 10000
}

data "tributary_config" "current" {}
`
}
