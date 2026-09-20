package main

import (
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceTelemetry() *schema.Resource {
	return &schema.Resource{
		Description: "Manages the gateway telemetry configuration.",

		Create: resourceTelemetryUpdate,
		Read:   resourceTelemetryRead,
		Update: resourceTelemetryUpdate,
		Delete: resourceTelemetryDelete,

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

func resourceTelemetryRead(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	telemetry := client.GetTelemetry()

	d.SetId("telemetry")
	d.Set("enabled", telemetry.Enabled)
	d.Set("service_name", telemetry.ServiceName)
	return nil
}

func resourceTelemetryUpdate(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)

	telemetry := TelemetryConfig{
		Enabled:     d.Get("enabled").(bool),
		ServiceName: d.Get("service_name").(string),
	}

	client.SetTelemetry(telemetry)
	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("telemetry")
	return resourceTelemetryRead(d, meta)
}

func resourceTelemetryDelete(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)

	telemetry := TelemetryConfig{
		Enabled:     false,
		ServiceName: "ai-gateway",
	}

	client.SetTelemetry(telemetry)
	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("")
	return nil
}
