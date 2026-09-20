package main

import (
	"context"
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceProvider() *schema.Resource {
	return &schema.Resource{
		Description:   "Manages an AI provider configuration (e.g., OpenAI, Anthropic).",
		CreateContext: resourceProviderUpdate,
		ReadContext:   resourceProviderRead,
		UpdateContext: resourceProviderUpdate,
		DeleteContext: resourceProviderDelete,

		Schema: map[string]*schema.Schema{
			"name": {
				Type:        schema.TypeString,
				Required:    true,
				ForceNew:    true,
				Description: "Unique name for the provider (e.g., 'openai', 'anthropic')",
			},
			"api_key": {
				Type:        schema.TypeString,
				Required:    true,
				Sensitive:   true,
				Description: "API key for the provider",
			},
			"base_url": {
				Type:        schema.TypeString,
				Required:    true,
				Description: "Base URL for the provider's API",
			},
			"models": {
				Type:        schema.TypeList,
				Required:    true,
				Elem:        &schema.Schema{Type: schema.TypeString},
				Description: "List of models supported by this provider",
			},
		},
	}
}

func resourceProviderRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	name := d.Get("name").(string)

	provider, ok := client.GetProvider(name)
	if !ok {
		d.SetId("")
		return nil
	}

	d.SetId(name)
	if err := d.Set("name", name); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("api_key", provider.APIKey); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("base_url", provider.BaseURL); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("models", provider.Models); err != nil {
		return diag.FromErr(err)
	}
	return nil
}

func resourceProviderUpdate(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	name := d.Get("name").(string)

	models := make([]string, 0, len(d.Get("models").([]any)))
	for _, m := range d.Get("models").([]any) {
		models = append(models, m.(string))
	}

	provider := ProviderConfig{
		APIKey:  d.Get("api_key").(string),
		BaseURL: d.Get("base_url").(string),
		Models:  models,
	}

	client.SetProvider(name, provider)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId(name)
	return resourceProviderRead(context.Background(), d, meta)
}

func resourceProviderDelete(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	name := d.Get("name").(string)

	client.DeleteProvider(name)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("")
	return nil
}
