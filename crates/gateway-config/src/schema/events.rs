use serde::{Deserialize, Serialize};

use super::default_true;

/// Event system configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventConfig {
    /// Enable the internal event bus
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Maximum events buffered in the broadcast channel
    #[serde(default = "default_event_capacity")]
    pub capacity: usize,
    /// Webhook subscriptions for external event delivery
    #[serde(default)]
    pub webhooks: Vec<WebhookConfig>,
    /// SSE endpoint configuration
    #[serde(default)]
    pub sse: SseConfig,
    /// WebSocket endpoint configuration
    #[serde(default)]
    pub websocket: WebSocketConfig,
    /// Plugin configurations
    #[serde(default)]
    pub plugins: Vec<PluginConfig>,
}

impl Default for EventConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            capacity: 1024,
            webhooks: Vec::new(),
            sse: SseConfig::default(),
            websocket: WebSocketConfig::default(),
            plugins: Vec::new(),
        }
    }
}

fn default_event_capacity() -> usize {
    1024
}

/// External webhook subscription configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    #[serde(default)]
    pub auth: WebhookAuthConfig,
    #[serde(default)]
    pub retry: WebhookRetryConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebhookAuthConfig {
    #[serde(default = "default_webhook_auth_type")]
    pub auth_type: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub secret: String,
}

fn default_webhook_auth_type() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookRetryConfig {
    #[serde(default = "default_max_attempts")]
    pub max_attempts: u32,
    #[serde(default = "default_backoff")]
    pub backoff: String,
}

impl Default for WebhookRetryConfig {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            backoff: "exponential".to_string(),
        }
    }
}

fn default_max_attempts() -> u32 {
    3
}

fn default_backoff() -> String {
    "exponential".to_string()
}

/// SSE endpoint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SseConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_sse_path")]
    pub path: String,
    #[serde(default = "default_sse_rate_limit")]
    pub rate_limit_per_minute: u32,
}

impl Default for SseConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: "/events/stream".to_string(),
            rate_limit_per_minute: 100,
        }
    }
}

fn default_sse_path() -> String {
    "/events/stream".to_string()
}

fn default_sse_rate_limit() -> u32 {
    100
}

/// WebSocket endpoint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSocketConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_ws_path")]
    pub path: String,
    #[serde(default = "default_ws_max_conn")]
    pub max_connections: u32,
}

impl Default for WebSocketConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: "/events/ws".to_string(),
            max_connections: 100,
        }
    }
}

fn default_ws_path() -> String {
    "/events/ws".to_string()
}

fn default_ws_max_conn() -> u32 {
    100
}

/// Plugin configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub subscribe_to: Vec<String>,
    #[serde(default)]
    pub config: serde_json::Value,
}
