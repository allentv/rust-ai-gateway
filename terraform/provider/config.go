package main

import (
	"fmt"
	"os"
	"sync"

	"gopkg.in/yaml.v3"
)

// GatewayConfig represents the gateway YAML configuration structure.
type GatewayConfig struct {
	Server    ServerConfig              `yaml:"server"`
	Providers map[string]ProviderConfig `yaml:"providers"`
	Routing   RoutingConfig             `yaml:"routing"`
	Cache     CacheConfig               `yaml:"cache"`
	Telemetry TelemetryConfig           `yaml:"telemetry"`
	Metering  MeteringConfig            `yaml:"metering"`
	Auth      AuthConfig                `yaml:"auth"`
	Storage   StorageConfig             `yaml:"storage"`
}

// ServerConfig is the gateway bind address and worker pool.
type ServerConfig struct {
	Host    string `yaml:"host"`
	Port    int    `yaml:"port"`
	Workers int    `yaml:"workers"`
}

// ProviderConfig is an upstream AI provider connection (API key, base URL, models).
type ProviderConfig struct {
	APIKey    string           `yaml:"api_key"`
	BaseURL   string           `yaml:"base_url"`
	Models    []string         `yaml:"models"`
	RateLimit *RateLimitConfig `yaml:"rate_limit,omitempty"`
}

// RateLimitConfig caps requests and tokens per minute for a provider.
type RateLimitConfig struct {
	RequestsPerMinute int `yaml:"requests_per_minute"`
	TokensPerMinute   int `yaml:"tokens_per_minute"`
}

// RoutingConfig selects the default provider and ordered fallbacks.
type RoutingConfig struct {
	DefaultProvider string   `yaml:"default_provider"`
	Fallbacks       []string `yaml:"fallback_providers"`
}

// CacheConfig controls response caching (memory or Redis backend).
type CacheConfig struct {
	Enabled  bool   `yaml:"enabled"`
	Backend  string `yaml:"backend"`
	TTL      int    `yaml:"ttl_seconds"`
	MaxSize  int    `yaml:"max_size"`
	PoolSize int    `yaml:"pool_size,omitempty"`
	RedisURL string `yaml:"redis_url,omitempty"`
}

// TelemetryConfig enables OpenTelemetry export.
type TelemetryConfig struct {
	Enabled     bool   `yaml:"enabled"`
	ServiceName string `yaml:"service_name"`
}

// MeteringConfig enables token usage metering.
type MeteringConfig struct {
	Enabled bool `yaml:"enabled"`
}

// AuthConfig controls API key validation for incoming requests.
type AuthConfig struct {
	APIKeys  []string `yaml:"api_keys"`
	Required bool     `yaml:"required"`
}

// StorageConfig selects the persistence backend (SQLite, Postgres, MySQL).
type StorageConfig struct {
	Backend        string `yaml:"backend"`
	DatabaseURL    string `yaml:"database_url,omitempty"`
	DatabasePath   string `yaml:"database_path,omitempty"`
	MaxConnections int    `yaml:"max_connections,omitempty"`
}

// ConfigManager handles reading and writing the gateway configuration.
type ConfigManager struct {
	path   string
	config *GatewayConfig
	mu     sync.RWMutex
}

// NewGatewayConfig creates a new ConfigManager, loading the config from disk.
func NewGatewayConfig(path string) (*ConfigManager, error) {
	mgr := &ConfigManager{path: path}
	if err := mgr.load(); err != nil {
		return nil, err
	}
	return mgr, nil
}

func (m *ConfigManager) load() error {
	m.mu.Lock()
	defer m.mu.Unlock()

	data, err := os.ReadFile(m.path)
	if err != nil {
		if os.IsNotExist(err) {
			m.config = &GatewayConfig{
				Server: ServerConfig{
					Host:    "0.0.0.0",
					Port:    8080,
					Workers: 4,
				},
				Providers: make(map[string]ProviderConfig),
				Routing: RoutingConfig{
					DefaultProvider: "openai",
				},
				Cache: CacheConfig{
					Enabled: true,
					Backend: "memory",
					TTL:     3600,
					MaxSize: 10000,
				},
				Telemetry: TelemetryConfig{
					Enabled:     false,
					ServiceName: "ai-gateway",
				},
			}
			return nil
		}
		return fmt.Errorf("failed to read config: %w", err)
	}

	var config GatewayConfig
	if err := yaml.Unmarshal(data, &config); err != nil {
		return fmt.Errorf("failed to parse config: %w", err)
	}

	m.config = &config
	return nil
}

func (m *ConfigManager) Save() error {
	m.mu.RLock()
	defer m.mu.RUnlock()

	data, err := yaml.Marshal(m.config)
	if err != nil {
		return fmt.Errorf("failed to marshal config: %w", err)
	}

	if err := os.WriteFile(m.path, data, 0644); err != nil {
		return fmt.Errorf("failed to write config: %w", err)
	}

	return nil
}

func (m *ConfigManager) GetServer() ServerConfig {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.config.Server
}

func (m *ConfigManager) SetServer(server ServerConfig) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.config.Server = server
}

func (m *ConfigManager) GetProvider(name string) (ProviderConfig, bool) {
	m.mu.RLock()
	defer m.mu.RUnlock()
	p, ok := m.config.Providers[name]
	return p, ok
}

func (m *ConfigManager) SetProvider(name string, provider ProviderConfig) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.config.Providers == nil {
		m.config.Providers = make(map[string]ProviderConfig)
	}
	m.config.Providers[name] = provider
}

func (m *ConfigManager) DeleteProvider(name string) {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.config.Providers, name)
}

func (m *ConfigManager) GetRouting() RoutingConfig {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.config.Routing
}

func (m *ConfigManager) SetRouting(routing RoutingConfig) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.config.Routing = routing
}

func (m *ConfigManager) GetCache() CacheConfig {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.config.Cache
}

func (m *ConfigManager) SetCache(cache CacheConfig) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.config.Cache = cache
}

func (m *ConfigManager) GetRateLimit(providerName string) (*RateLimitConfig, bool) {
	m.mu.RLock()
	defer m.mu.RUnlock()
	p, ok := m.config.Providers[providerName]
	if !ok || p.RateLimit == nil {
		return nil, ok
	}
	return p.RateLimit, true
}

func (m *ConfigManager) SetRateLimit(providerName string, rl RateLimitConfig) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	p, ok := m.config.Providers[providerName]
	if !ok {
		return fmt.Errorf("provider %q not found", providerName)
	}
	p.RateLimit = &rl
	m.config.Providers[providerName] = p
	return nil
}

func (m *ConfigManager) GetTelemetry() TelemetryConfig {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.config.Telemetry
}

func (m *ConfigManager) SetTelemetry(telemetry TelemetryConfig) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.config.Telemetry = telemetry
}

func (m *ConfigManager) GetAllProviders() map[string]ProviderConfig {
	m.mu.RLock()
	defer m.mu.RUnlock()
	result := make(map[string]ProviderConfig, len(m.config.Providers))
	for k, v := range m.config.Providers {
		result[k] = v
	}
	return result
}
