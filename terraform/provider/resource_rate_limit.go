package main

import (
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceRateLimit() *schema.Resource {
	return &schema.Resource{
		Description: "Manages rate limiting for a specific provider.",

		Create: resourceRateLimitUpdate,
		Read:   resourceRateLimitRead,
		Update: resourceRateLimitUpdate,
		Delete: resourceRateLimitDelete,

		Schema: map[string]*schema.Schema{
			"provider_name": {
				Type:        schema.TypeString,
				Required:    true,
				ForceNew:    true,
				Description: "Name of the provider to apply rate limits to",
			},
			"requests_per_minute": {
				Type:        schema.TypeInt,
				Required:    true,
				Description: "Maximum requests per minute",
			},
			"tokens_per_minute": {
				Type:        schema.TypeInt,
				Required:    true,
				Description: "Maximum tokens per minute",
			},
		},
	}
}

func resourceRateLimitRead(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	providerName := d.Get("provider_name").(string)

	rl, ok := client.GetRateLimit(providerName)
	if !ok {
		d.SetId("")
		return nil
	}

	d.SetId(providerName)
	d.Set("provider_name", providerName)
	d.Set("requests_per_minute", rl.RequestsPerMinute)
	d.Set("tokens_per_minute", rl.TokensPerMinute)
	return nil
}

func resourceRateLimitUpdate(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	providerName := d.Get("provider_name").(string)

	rl := RateLimitConfig{
		RequestsPerMinute: d.Get("requests_per_minute").(int),
		TokensPerMinute:   d.Get("tokens_per_minute").(int),
	}

	if err := client.SetRateLimit(providerName, rl); err != nil {
		return err
	}

	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId(providerName)
	return resourceRateLimitRead(d, meta)
}

func resourceRateLimitDelete(d *schema.ResourceData, meta interface{}) error {
	client := meta.(*ConfigManager)
	providerName := d.Get("provider_name").(string)

	rl := RateLimitConfig{
		RequestsPerMinute: 60,
		TokensPerMinute:   100000,
	}

	if err := client.SetRateLimit(providerName, rl); err != nil {
		return err
	}

	if err := client.Save(); err != nil {
		return fmt.Errorf("failed to save config: %w", err)
	}

	d.SetId("")
	return nil
}
