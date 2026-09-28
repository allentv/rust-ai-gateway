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

/// Webhook TLS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookTlsConfig {
    /// Verify server certificate (default: true).
    #[serde(default = "default_true")]
    pub verify: bool,
    /// Optional custom CA certificate for webhook server verification (PEM format).
    #[serde(default)]
    pub ca_cert: Option<String>,
}

impl Default for WebhookTlsConfig {
    fn default() -> Self {
        Self {
            verify: true,
            ca_cert: None,
        }
    }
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
    /// TLS configuration for outbound webhook connections.
    #[serde(default)]
    pub tls: WebhookTlsConfig,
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

#[cfg(test)]
mod tests {
    use super::*;

    // ── EventConfig ────────────────────────────────────────────────

    #[test]
    fn event_config_default_values() {
        let cfg = EventConfig::default();
        assert!(!cfg.enabled, "enabled defaults to false");
        assert_eq!(cfg.capacity, 1024);
        assert!(cfg.webhooks.is_empty());
        assert!(cfg.plugins.is_empty());
        assert_eq!(cfg.sse.path, "/events/stream");
        assert_eq!(cfg.websocket.path, "/events/ws");
    }

    #[test]
    fn event_config_serde_roundtrip() {
        let cfg = EventConfig {
            enabled: true,
            capacity: 512,
            webhooks: vec![WebhookConfig {
                name: "test".into(),
                url: "https://example.com/hook".into(),
                events: vec!["CacheHit".into()],
                auth: WebhookAuthConfig::default(),
                retry: WebhookRetryConfig::default(),
                tls: WebhookTlsConfig::default(),
            }],
            sse: SseConfig {
                enabled: true,
                path: "/sse".into(),
                rate_limit_per_minute: 50,
            },
            websocket: WebSocketConfig {
                enabled: true,
                path: "/ws".into(),
                max_connections: 200,
            },
            plugins: vec![PluginConfig {
                name: "logger".into(),
                enabled: true,
                priority: 1,
                subscribe_to: vec!["CacheHit".into()],
                config: serde_json::json!({"level": "info"}),
            }],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: EventConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.capacity, 512);
        assert_eq!(decoded.webhooks.len(), 1);
        assert_eq!(decoded.webhooks[0].name, "test");
        assert!(decoded.sse.enabled);
        assert_eq!(decoded.websocket.max_connections, 200);
        assert_eq!(decoded.plugins[0].name, "logger");
    }

    #[test]
    fn event_config_partial_json_uses_defaults() {
        let json = r#"{"enabled": true}"#;
        let cfg: EventConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.capacity, 1024); // default
        assert!(cfg.webhooks.is_empty()); // default
    }

    // ── WebhookConfig ──────────────────────────────────────────────

    #[test]
    fn webhook_auth_config_defaults() {
        let auth = WebhookAuthConfig::default();
        // #[derive(Default)] gives "", not serde's "none" default
        assert!(auth.auth_type.is_empty());
        assert!(auth.token.is_empty());
        assert!(auth.secret.is_empty());
    }

    #[test]
    fn webhook_auth_config_serde_uses_auth_type_default() {
        let json = r#"{}"#;
        let auth: WebhookAuthConfig = serde_json::from_str(json).unwrap();
        assert_eq!(auth.auth_type, "none"); // serde default fn
    }

    #[test]
    fn webhook_retry_config_defaults() {
        let retry = WebhookRetryConfig::default();
        assert_eq!(retry.max_attempts, 3);
        assert_eq!(retry.backoff, "exponential");
    }

    // ── SseConfig ──────────────────────────────────────────────────

    #[test]
    fn sse_config_defaults() {
        let cfg = SseConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.path, "/events/stream");
        assert_eq!(cfg.rate_limit_per_minute, 100);
    }

    #[test]
    fn sse_config_partial_json() {
        let json = r#"{"enabled": true}"#;
        let cfg: SseConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.path, "/events/stream"); // default
        assert_eq!(cfg.rate_limit_per_minute, 100); // default
    }

    // ── WebSocketConfig ────────────────────────────────────────────

    #[test]
    fn websocket_config_defaults() {
        let cfg = WebSocketConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.path, "/events/ws");
        assert_eq!(cfg.max_connections, 100);
    }

    // ── PluginConfig ───────────────────────────────────────────────

    #[test]
    fn plugin_config_defaults() {
        let cfg = PluginConfig {
            name: "test".into(),
            enabled: true, // not defaulted in struct, but set explicitly
            priority: 0,   // default
            subscribe_to: vec![],
            config: serde_json::Value::Null,
        };
        assert_eq!(cfg.priority, 0);
        assert!(cfg.subscribe_to.is_empty());
    }

    #[test]
    fn plugin_config_serde_roundtrip() {
        let cfg = PluginConfig {
            name: "audit".into(),
            enabled: false,
            priority: 10,
            subscribe_to: vec!["CacheHit".into(), "RateLimitExceeded".into()],
            config: serde_json::json!({"endpoint": "https://audit.example.com"}),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: PluginConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, "audit");
        assert!(!decoded.enabled);
        assert_eq!(decoded.priority, 10);
        assert_eq!(decoded.subscribe_to.len(), 2);
    }
}

#[test]
fn webhook_tls_config_default() {
    let cfg = WebhookTlsConfig::default();
    assert!(cfg.verify);
    assert!(cfg.ca_cert.is_none());
}

#[test]
fn webhook_tls_config_serde_roundtrip() {
    let cfg = WebhookTlsConfig {
        verify: false,
        ca_cert: Some("/etc/tls/ca.pem".to_string()),
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: WebhookTlsConfig = serde_json::from_str(&json).unwrap();
    assert!(!decoded.verify);
    assert_eq!(decoded.ca_cert.as_deref(), Some("/etc/tls/ca.pem"));
}

#[test]
fn webhook_config_with_tls() {
    let json = r#"{
            "name": "audit",
            "url": "https://audit.example.com/events",
            "events": ["CacheHit"],
            "tls": {
                "verify": true,
                "ca_cert": "/etc/tls/ca.pem"
            }
        }"#;
    let cfg: WebhookConfig = serde_json::from_str(json).unwrap();
    assert!(cfg.tls.verify);
    assert_eq!(cfg.tls.ca_cert.as_deref(), Some("/etc/tls/ca.pem"));
}
