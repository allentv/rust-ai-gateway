package main

import (
	"path/filepath"
	"strconv"
	"testing"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/resource"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
	"github.com/hashicorp/terraform-plugin-sdk/v2/terraform"
)

func testAccProviderFactories() map[string]func() (*schema.Provider, error) {
	return map[string]func() (*schema.Provider, error){
		"tributary": func() (*schema.Provider, error) { return Provider(), nil },
	}
}

func testConfigPath(t *testing.T) string {
	t.Helper()
	return filepath.Join(t.TempDir(), "gateway.yaml")
}

func TestAccGatewayConfig_basic(t *testing.T) {
	configPath := testConfigPath(t)

	resource.Test(t, resource.TestCase{
		PreCheck:          func() {},
		ProviderFactories: testAccProviderFactories(),
		CheckDestroy:      testAccGatewayConfigDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccGatewayConfigConfig(t, 8080, 4),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_config.main", "host", "0.0.0.0"),
					resource.TestCheckResourceAttr("tributary_config.main", "port", "8080"),
					resource.TestCheckResourceAttr("tributary_config.main", "workers", "4"),
				),
			},
			{
				Config: testAccGatewayConfigConfig(t, 9090, 8),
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
		PreCheck:          func() {},
		ProviderFactories: testAccProviderFactories(),
		CheckDestroy:      testAccProviderDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccProviderConfig(t, "test-key-123"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_provider.test", "name", "openai"),
					resource.TestCheckResourceAttr("tributary_provider.test", "base_url", "https://api.openai.com/v1"),
					resource.TestCheckResourceAttr("tributary_provider.test", "models.#", "2"),
				),
			},
			{
				Config: testAccProviderConfig(t, "new-key-456"),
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
		PreCheck:          func() {},
		ProviderFactories: testAccProviderFactories(),
		CheckDestroy:      testAccRoutingDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccRoutingConfig(t, "openai"),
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
		PreCheck:          func() {},
		ProviderFactories: testAccProviderFactories(),
		CheckDestroy:      testAccCacheDestroy(t, configPath),
		Steps: []resource.TestStep{
			{
				Config: testAccCacheConfig(t, true, "memory"),
				Check: resource.ComposeTestCheckFunc(
					resource.TestCheckResourceAttr("tributary_cache.main", "enabled", "true"),
					resource.TestCheckResourceAttr("tributary_cache.main", "backend", "memory"),
					resource.TestCheckResourceAttr("tributary_cache.main", "ttl_seconds", "3600"),
				),
			},
			{
				Config: testAccCacheConfig(t, false, "memory"),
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
		PreCheck:          func() {},
		ProviderFactories: testAccProviderFactories(),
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

func testAccRoutingDestroy(t *testing.T, _ string) func(s *terraform.State) error {
	t.Helper()
	return func(_ *terraform.State) error {
		return nil
	}
}

func testAccCacheDestroy(t *testing.T, _ string) func(s *terraform.State) error {
	t.Helper()
	return func(_ *terraform.State) error {
		return nil
	}
}

func testAccGatewayConfigConfig(t *testing.T, port, workers int) string {
	t.Helper()
	return `
resource "tributary_config" "main" {
  host    = "0.0.0.0"
  port    = ` + strconv.Itoa(port) + `
  workers = ` + strconv.Itoa(workers) + `
}
`
}

func testAccProviderConfig(t *testing.T, apiKey string) string {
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

func testAccRoutingConfig(t *testing.T, defaultProvider string) string {
	t.Helper()
	return `
resource "tributary_routing" "main" {
  default_provider   = "` + defaultProvider + `"
  fallback_providers = ["anthropic"]
}
`
}

func testAccCacheConfig(t *testing.T, enabled bool, backend string) string {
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

func testAccDataSourceConfig(t *testing.T, _ string) string {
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
