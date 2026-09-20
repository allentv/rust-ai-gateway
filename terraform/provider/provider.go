package main

import (
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

// Provider returns the rust-ai-gateway terraform provider.
func Provider() *schema.Provider {
	return &schema.Provider{
		Schema: map[string]*schema.Schema{
			"config_path": {
				Type:        schema.TypeString,
				Required:    true,
				DefaultFunc: schema.EnvDefaultFunc("RUST_AI_GATEWAY_CONFIG", "gateway.yaml"),
				Description: "Path to the gateway configuration YAML file",
			},
		},
		ResourcesMap: map[string]*schema.Resource{
			"rust-ai-gateway_config":     resourceGatewayConfig(),
			"rust-ai-gateway_provider":   resourceProvider(),
			"rust-ai-gateway_routing":    resourceRouting(),
			"rust-ai-gateway_cache":      resourceCache(),
			"rust-ai-gateway_rate-limit": resourceRateLimit(),
			"rust-ai-gateway_telemetry":  resourceTelemetry(),
		},
		DataSourcesMap: map[string]*schema.Resource{
			"rust-ai-gateway_config": dataSourceConfig(),
		},
		ConfigureFunc: func(d *schema.ResourceData) (interface{}, error) {
			configPath := d.Get("config_path").(string)
			return NewGatewayConfig(configPath)
		},
	}
}
