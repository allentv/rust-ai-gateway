package main

import (
	"context"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func dataSourceConfig() *schema.Resource {
	return &schema.Resource{
		Description: "Reads the current gateway configuration.",
		ReadContext: dataSourceConfigRead,

		Schema: map[string]*schema.Schema{
			"host": {
				Type:     schema.TypeString,
				Computed: true,
			},
			"port": {
				Type:     schema.TypeInt,
				Computed: true,
			},
			"workers": {
				Type:     schema.TypeInt,
				Computed: true,
			},
			"default_provider": {
				Type:     schema.TypeString,
				Computed: true,
			},
			"fallback_providers": {
				Type:     schema.TypeList,
				Computed: true,
				Elem:     &schema.Schema{Type: schema.TypeString},
			},
			"cache_enabled": {
				Type:     schema.TypeBool,
				Computed: true,
			},
			"cache_backend": {
				Type:     schema.TypeString,
				Computed: true,
			},
			"providers": {
				Type:     schema.TypeMap,
				Computed: true,
				Elem:     &schema.Schema{Type: schema.TypeString},
			},
		},
	}
}

func dataSourceConfigRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	server := client.GetServer()
	routing := client.GetRouting()
	cache := client.GetCache()
	providers := client.GetAllProviders()

	d.SetId("gateway-config")
	if err := d.Set("host", server.Host); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("port", server.Port); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("workers", server.Workers); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("default_provider", routing.DefaultProvider); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("fallback_providers", routing.Fallbacks); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("cache_enabled", cache.Enabled); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("cache_backend", cache.Backend); err != nil {
		return diag.FromErr(err)
	}

	providerNames := make(map[string]string, len(providers))
	for name := range providers {
		providerNames[name] = name
	}
	if err := d.Set("providers", providerNames); err != nil {
		return diag.FromErr(err)
	}

	return nil
}
