package main

import (
	"context"
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceRouting() *schema.Resource {
	return &schema.Resource{
		Description:   "Manages the gateway routing configuration.",
		CreateContext: resourceRoutingUpdate,
		ReadContext:   resourceRoutingRead,
		UpdateContext: resourceRoutingUpdate,
		DeleteContext: resourceRoutingDelete,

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

func resourceRoutingRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	routing := client.GetRouting()

	d.SetId("routing")
	if err := d.Set("default_provider", routing.DefaultProvider); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("fallback_providers", routing.Fallbacks); err != nil {
		return diag.FromErr(err)
	}
	return nil
}

func resourceRoutingUpdate(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	fallbacks := make([]string, 0, len(d.Get("fallback_providers").([]any)))
	for _, f := range d.Get("fallback_providers").([]any) {
		fallbacks = append(fallbacks, f.(string))
	}

	routing := RoutingConfig{
		DefaultProvider: d.Get("default_provider").(string),
		Fallbacks:       fallbacks,
	}

	client.SetRouting(routing)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("routing")
	return resourceRoutingRead(context.Background(), d, meta)
}

func resourceRoutingDelete(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	routing := RoutingConfig{
		DefaultProvider: "openai",
		Fallbacks:       []string{},
	}

	client.SetRouting(routing)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("")
	return nil
}
