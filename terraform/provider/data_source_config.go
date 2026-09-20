package main

import (
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func dataSourceConfig() *schema.Resource {
	return &schema.Resource{
		Description: "Reads the current gateway configuration.",

		Read: dataSourceConfigRead,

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

func dataSourceConfigRead(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	server := client.GetServer()
	routing := client.GetRouting()
	cache := client.GetCache()
	providers := client.GetAllProviders()

	d.SetId("gateway-config")
	d.Set("host", server.Host)
	d.Set("port", server.Port)
	d.Set("workers", server.Workers)
	d.Set("default_provider", routing.DefaultProvider)
	d.Set("fallback_providers", routing.Fallbacks)
	d.Set("cache_enabled", cache.Enabled)
	d.Set("cache_backend", cache.Backend)

	providerNames := make(map[string]string, len(providers))
	for name := range providers {
		providerNames[name] = name
	}
	d.Set("providers", providerNames)

	return nil
}
