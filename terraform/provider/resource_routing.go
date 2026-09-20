package main

import (
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceRouting() *schema.Resource {
	return &schema.Resource{
		Description: "Manages the gateway routing configuration.",

		Create: resourceRoutingUpdate,
		Read:   resourceRoutingRead,
		Update: resourceRoutingUpdate,
		Delete: resourceRoutingDelete,

		Schema: map[string]*schema.Schema{
			"default_provider": {
				Type:        schema.TypeString,
				Required:    true,
				Description: "The default provider to route requests to",
			},
			"fallback_providers": {
				Type:        schema.TypeList,
				Optional:    true,
				Elem:        &schema.Schema{Type: schema.TypeString},
				Description: "Ordered list of fallback providers",
			},
		},
	}
}

func resourceRoutingRead(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	routing := client.GetRouting()

	d.SetId("routing")
	d.Set("default_provider", routing.DefaultProvider)
	d.Set("fallback_providers", routing.Fallbacks)
	return nil
}

func resourceRoutingUpdate(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)

	fallbacks := make([]string, 0, len(d.Get("fallback_providers").([]interface{})))
	for _, f := range d.Get("fallback_providers").([]interface{}) {
		fallbacks = append(fallbacks, f.(string))
	}

	routing := RoutingConfig{
		DefaultProvider: d.Get("default_provider").(string),
		Fallbacks:       fallbacks,
	}

	client.SetRouting(routing)
	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("routing")
	return resourceRoutingRead(d, meta)
}

func resourceRoutingDelete(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)

	routing := RoutingConfig{
		DefaultProvider: "openai",
		Fallbacks:       []string{},
	}

	client.SetRouting(routing)
	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("")
	return nil
}
