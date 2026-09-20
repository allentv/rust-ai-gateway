package main

import (
	"context"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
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
		ConfigureContextFunc: func(_ context.Context, d *schema.ResourceData) (any, diag.Diagnostics) {
			configPath := d.Get("config_path").(string)
			mgr, err := NewGatewayConfig(configPath)
			if err != nil {
				return nil, diag.Diagnostics{{Severity: diag.Error, Summary: err.Error()}}
			}
			return mgr, nil
		},
	}
}
