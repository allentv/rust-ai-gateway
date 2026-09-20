package main

import (
	"context"
	"fmt"

	"github.com/hashicorp/terraform-plugin-sdk/v2/diag"
	"github.com/hashicorp/terraform-plugin-sdk/v2/helper/schema"
)

func resourceCache() *schema.Resource {
	return &schema.Resource{
		Description:   "Manages the gateway response cache configuration.",
		CreateContext: resourceCacheUpdate,
		ReadContext:   resourceCacheRead,
		UpdateContext: resourceCacheUpdate,
		DeleteContext: resourceCacheDelete,

		Schema: map[string]*schema.Schema{
			"enabled": {
				Type:        schema.TypeBool,
				Optional:    true,
				Default:     true,
				Description: "Whether response caching is enabled",
			},
			"backend": {
				Type:        schema.TypeString,
				Optional:    true,
				Default:     "memory",
				Description: "Cache backend type: 'memory' or 'redis'",
			},
			"ttl_seconds": {
				Type:        schema.TypeInt,
				Optional:    true,
				Default:     3600,
				Description: "Time-to-live for cached responses in seconds",
			},
			"max_size": {
				Type:        schema.TypeInt,
				Optional:    true,
				Default:     10000,
				Description: "Maximum number of cached entries",
			},
			"pool_size": {
				Type:        schema.TypeInt,
				Optional:    true,
				Default:     5,
				Description: "Connection pool size (Redis only)",
			},
			"redis_url": {
				Type:        schema.TypeString,
				Optional:    true,
				Description: "Redis connection URL (when backend='redis')",
			},
		},
	}
}

func resourceCacheRead(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)
	cache := client.GetCache()

	d.SetId("cache")
	if err := d.Set("enabled", cache.Enabled); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("backend", cache.Backend); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("ttl_seconds", cache.TTL); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("max_size", cache.MaxSize); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("pool_size", cache.PoolSize); err != nil {
		return diag.FromErr(err)
	}
	if err := d.Set("redis_url", cache.RedisURL); err != nil {
		return diag.FromErr(err)
	}
	return nil
}

func resourceCacheUpdate(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	cache := CacheConfig{
		Enabled:  d.Get("enabled").(bool),
		Backend:  d.Get("backend").(string),
		TTL:      d.Get("ttl_seconds").(int),
		MaxSize:  d.Get("max_size").(int),
		PoolSize: d.Get("pool_size").(int),
		RedisURL: d.Get("redis_url").(string),
	}

	client.SetCache(cache)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("cache")
	return resourceCacheRead(context.Background(), d, meta)
}

func resourceCacheDelete(_ context.Context, d *schema.ResourceData, meta any) diag.Diagnostics {
	client := meta.(*ConfigManager)

	cache := CacheConfig{
		Enabled: false,
		Backend: "memory",
		TTL:     3600,
		MaxSize: 10000,
	}

	client.SetCache(cache)
	if err := client.Save(); err != nil {
		return diag.FromErr(fmt.Errorf("failed to save config: %w", err))
	}

	d.SetId("")
	return nil
}
