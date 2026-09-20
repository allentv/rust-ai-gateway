package main

import (
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceGatewayConfig() *schema.Resource {
	return &schema.Resource{
		Description: "Manages the core gateway server configuration.",

		Create: resourceGatewayConfigUpdate,
		Read:   resourceGatewayConfigRead,
		Update: resourceGatewayConfigUpdate,
		Delete: resourceGatewayConfigDelete,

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

func resourceGatewayConfigRead(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	server := client.GetServer()

	d.SetId("gateway-config")
	d.Set("host", server.Host)
	d.Set("port", server.Port)
	d.Set("workers", server.Workers)
	return nil
}

func resourceGatewayConfigUpdate(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)

	server := ServerConfig{
		Host:    d.Get("host").(string),
		Port:    d.Get("port").(int),
		Workers: d.Get("workers").(int),
	}

	client.SetServer(server)
	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("gateway-config")
	return resourceGatewayConfigRead(d, meta)
}

func resourceGatewayConfigDelete(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)

	server := ServerConfig{
		Host:    "0.0.0.0",
		Port:    8080,
		Workers: 4,
	}

	client.SetServer(server)
	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("")
	return nil
}
