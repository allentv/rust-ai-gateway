package main

import (
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

// Provider returns the tributary terraform provider.
func Provider() *schema.Provider {
	return &schema.Provider{
		Schema: map[string]*schema.Schema{
			"config_path": {
				Type:        schema.TypeString,
				Required:    true,
				DefaultFunc: schema.EnvDefaultFunc("TRIBUTARY_CONFIG", "gateway.yaml"),
				Description: "Path to the gateway configuration YAML file",
			},
		},
		ResourcesMap: map[string]*schema.Resource{
			"tributary_config":     resourceGatewayConfig(),
			"tributary_provider":   resourceProvider(),
			"tributary_routing":    resourceRouting(),
			"tributary_cache":      resourceCache(),
			"tributary_rate_limit": resourceRateLimit(),
			"tributary_telemetry":  resourceTelemetry(),
		},
		DataSourcesMap: map[string]*schema.Resource{
			"tributary_config": dataSourceConfig(),
		},
		ConfigureFunc: func(d *schema.ResourceData) (any, error) {
			configPath := d.Get("config_path").(string)
			return NewGatewayConfig(configPath)
		},
	}
}
