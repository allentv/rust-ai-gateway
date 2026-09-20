package main

import (
	"context"
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceRateLimit() *schema.Resource {
	return &schema.Resource{
		Description:   "Manages rate limiting for a specific provider.",
		CreateContext: resourceRateLimitUpdate,
		ReadContext:   resourceRateLimitRead,
		UpdateContext: resourceRateLimitUpdate,
		DeleteContext: resourceRateLimitDelete,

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

func resourceRateLimitRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	providerName := d.Get("provider_name").(string)

	rl, ok := client.GetRateLimit(providerName)
	if !ok {
		d.SetId("")
		return nil
	}

	d.SetId(providerName)
	if err := d.Set("provider_name", providerName); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("requests_per_minute", rl.RequestsPerMinute); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("tokens_per_minute", rl.TokensPerMinute); err != nil {
		return diag.FromErr(err)
	}
	return nil
}

func resourceRateLimitUpdate(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	providerName := d.Get("provider_name").(string)

	rl := RateLimitConfig{
		RequestsPerMinute: d.Get("requests_per_minute").(int),
		TokensPerMinute:   d.Get("tokens_per_minute").(int),
	}

	if err := client.SetRateLimit(providerName, rl); err != nil {
		return diag.FromErr(err)
	}

	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId(providerName)
	return resourceRateLimitRead(context.Background(), d, meta)
}

func resourceRateLimitDelete(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	providerName := d.Get("provider_name").(string)

	rl := RateLimitConfig{
		RequestsPerMinute: 60,
		TokensPerMinute:   100000,
	}

	if err := client.SetRateLimit(providerName, rl); err != nil {
		return diag.FromErr(err)
	}

	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("")
	return nil
}
