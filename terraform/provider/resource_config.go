package main

import (
	"context"
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceGatewayConfig() *schema.Resource {
	return &schema.Resource{
		Description:   "Manages the core gateway server configuration.",
		CreateContext: resourceGatewayConfigUpdate,
		ReadContext:   resourceGatewayConfigRead,
		UpdateContext: resourceGatewayConfigUpdate,
		DeleteContext: resourceGatewayConfigDelete,

		Schema: map[string]*schema.Schema{
			"host": {
				Type:        schema.TypeString,
				Optional:    true,
				Default:     "0.0.0.0",
				Description: "The host address the gateway listens on",
			},
			"port": {
				Type:        schema.TypeInt,
				Optional:    true,
				Default:     8080,
				Description: "The port the gateway listens on",
			},
			"workers": {
				Type:        schema.TypeInt,
				Optional:    true,
				Default:     4,
				Description: "Number of worker threads",
			},
		},
	}
}

func resourceGatewayConfigRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	server := client.GetServer()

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
	return nil
}

func resourceGatewayConfigUpdate(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	server := ServerConfig{
		Host:    d.Get("host").(string),
		Port:    d.Get("port").(int),
		Workers: d.Get("workers").(int),
	}

	client.SetServer(server)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("gateway-config")
	return resourceGatewayConfigRead(context.Background(), d, meta)
}

func resourceGatewayConfigDelete(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	server := ServerConfig{
		Host:    "0.0.0.0",
		Port:    8080,
		Workers: 4,
	}

	client.SetServer(server)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("")
	return nil
}
