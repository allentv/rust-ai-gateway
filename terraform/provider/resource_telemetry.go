package main

import (
	"context"
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceTelemetry() *schema.Resource {
	return &schema.Resource{
		Description:   "Manages the gateway telemetry configuration.",
		CreateContext: resourceTelemetryUpdate,
		ReadContext:   resourceTelemetryRead,
		UpdateContext: resourceTelemetryUpdate,
		DeleteContext: resourceTelemetryDelete,

		Schema: map[string]*schema.Schema{
			"enabled": {
				Type:        schema.TypeBool,
				Optional:    true,
				Default:     false,
				Description: "Whether telemetry collection is enabled",
			},
			"service_name": {
				Type:        schema.TypeString,
				Optional:    true,
				Default:     "ai-gateway",
				Description: "Service name for telemetry",
			},
		},
	}
}

func resourceTelemetryRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	telemetry := client.GetTelemetry()

	d.SetId("telemetry")
	if err := d.Set("enabled", telemetry.Enabled); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("service_name", telemetry.ServiceName); err != nil {
		return diag.FromErr(err)
	}
	return nil
}

func resourceTelemetryUpdate(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	telemetry := TelemetryConfig{
		Enabled:     d.Get("enabled").(bool),
		ServiceName: d.Get("service_name").(string),
	}

	client.SetTelemetry(telemetry)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("telemetry")
	return resourceTelemetryRead(context.Background(), d, meta)
}

func resourceTelemetryDelete(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	telemetry := TelemetryConfig{
		Enabled:     false,
		ServiceName: "ai-gateway",
	}

	client.SetTelemetry(telemetry)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("")
	return nil
}
