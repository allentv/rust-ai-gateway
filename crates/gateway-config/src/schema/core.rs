use serde::{Deserialize, Serialize};

/// TLS certificate configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TlsCertificateConfig {
    /// Domains this certificate serves (for SNI matching).
    pub domains: Vec<String>,
    /// Path to the certificate file (PEM format).
    pub cert_file: String,
    /// Path to the private key file (PEM format).
    pub key_file: String,
}

/// ACME (Let's Encrypt) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcmeConfig {
    /// Enable automatic certificate provisioning via ACME.
    #[serde(default)]
    pub enabled: bool,
    /// Contact email for ACME registration.
    #[serde(default)]
    pub email: Option<String>,
    /// Domains to request certificates for.
    #[serde(default)]
    pub domains: Vec<String>,
    /// Directory to store ACME state and certificates.
    #[serde(default = "default_acme_storage")]
    pub storage: String,
    /// Challenge type: "http-01" or "tls-alpn-01".
    #[serde(default = "default_acme_challenge")]
    pub challenge: String,
}

fn default_acme_storage() -> String {
    "/etc/gateway/acme".to_string()
}

fn default_acme_challenge() -> String {
    "http-01".to_string()
}

impl Default for AcmeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            email: None,
            domains: Vec::new(),
            storage: default_acme_storage(),
            challenge: default_acme_challenge(),
        }
    }
}

/// TLS configuration for the server
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TlsConfig {
    /// Enable TLS termination.
    #[serde(default)]
    pub enabled: bool,
    /// Path to the certificate file (PEM format).
    #[serde(default)]
    pub cert_file: Option<String>,
    /// Path to the private key file (PEM format).
    #[serde(default)]
    pub key_file: Option<String>,
    /// Additional certificates for SNI (Server Name Indication).
    #[serde(default)]
    pub certificates: Vec<TlsCertificateConfig>,
    /// ALPN protocols to advertise. Defaults to ["h2", "http/1.1"].
    #[serde(default = "default_alpn_protocols")]
    pub alpn_protocols: Vec<String>,
    /// ACME (Let's Encrypt) automatic certificate provisioning.
    #[serde(default)]
    pub acme: AcmeConfig,
}

fn default_alpn_protocols() -> Vec<String> {
    vec!["h2".to_string(), "http/1.1".to_string()]
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cert_file: None,
            key_file: None,
            certificates: Vec::new(),
            alpn_protocols: default_alpn_protocols(),
            acme: AcmeConfig::default(),
        }
    }
}

/// HTTP/2 configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Http2Config {
    /// Enable HTTP/2 support.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Maximum concurrent streams per connection.
    #[serde(default = "default_max_concurrent_streams")]
    pub max_concurrent_streams: u32,
    /// Initial window size for flow control (bytes).
    #[serde(default = "default_initial_window_size")]
    pub initial_window_size: u32,
}

impl Default for Http2Config {
    fn default() -> Self {
        Self {
            enabled: true,
            max_concurrent_streams: default_max_concurrent_streams(),
            initial_window_size: default_initial_window_size(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_max_concurrent_streams() -> u32 {
    100
}

fn default_initial_window_size() -> u32 {
    1048576 // 1MB
}

/// HTTP/3 (QUIC) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Http3Config {
    /// Enable HTTP/3 (QUIC) support.
    #[serde(default)]
    pub enabled: bool,
    /// UDP port for QUIC connections.
    #[serde(default = "default_http3_port")]
    pub port: u16,
    /// Maximum idle timeout before connection is closed.
    #[serde(default = "default_max_idle_timeout")]
    pub max_idle_timeout: u64,
    /// Maximum concurrent streams per connection.
    #[serde(default = "default_max_concurrent_streams")]
    pub max_concurrent_streams: u32,
    /// Initial maximum data (bytes) for the connection.
    #[serde(default = "default_initial_max_data")]
    pub initial_max_data: u32,
    /// Initial maximum stream data (bytes).
    #[serde(default = "default_initial_max_stream_data")]
    pub initial_max_stream_data: u32,
}

fn default_http3_port() -> u16 {
    8443
}

fn default_max_idle_timeout() -> u64 {
    30
}

fn default_initial_max_data() -> u32 {
    1048576 // 1MB
}

fn default_initial_max_stream_data() -> u32 {
    262144 // 256KB
}

impl Default for Http3Config {
    fn default() -> Self {
        Self {
            enabled: false,
            port: default_http3_port(),
            max_idle_timeout: default_max_idle_timeout(),
            max_concurrent_streams: default_max_concurrent_streams(),
            initial_max_data: default_initial_max_data(),
            initial_max_stream_data: default_initial_max_stream_data(),
        }
    }
}

/// Connection limits configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectionLimits {
    /// Maximum total connections (0 = unlimited).
    #[serde(default)]
    pub max_connections: usize,
    /// Maximum connections per IP (0 = unlimited).
    #[serde(default)]
    pub max_connections_per_ip: usize,
    /// Maximum concurrent requests (0 = unlimited).
    #[serde(default)]
    pub max_concurrent_requests: usize,
}

/// Server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_workers")]
    pub workers: usize,
    /// TLS configuration for HTTPS support.
    #[serde(default)]
    pub tls: TlsConfig,
    /// HTTP/2 configuration.
    #[serde(default)]
    pub http2: Http2Config,
    /// HTTP/3 (QUIC) configuration.
    #[serde(default)]
    pub http3: Http3Config,
    /// Connection limits.
    #[serde(default)]
    pub limits: ConnectionLimits,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    8080
}

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get())
        .unwrap_or(4)
}

/// Provider connection pool configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionPoolConfig {
    /// Maximum idle connections per host.
    #[serde(default = "default_max_idle_per_host")]
    pub max_idle_per_host: usize,
    /// Maximum idle duration (seconds) before connection is closed.
    #[serde(default = "default_pool_idle_timeout")]
    pub max_idle_duration: u64,
    /// Maximum total connections.
    #[serde(default = "default_max_connections")]
    pub max_connections: usize,
}

fn default_max_idle_per_host() -> usize {
    10
}

fn default_pool_idle_timeout() -> u64 {
    90
}

fn default_max_connections() -> usize {
    100
}

impl Default for ConnectionPoolConfig {
    fn default() -> Self {
        Self {
            max_idle_per_host: default_max_idle_per_host(),
            max_idle_duration: default_pool_idle_timeout(),
            max_connections: default_max_connections(),
        }
    }
}

/// Provider mTLS (mutual TLS) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtlsConfig {
    /// Path to the client certificate (PEM format).
    pub client_cert: String,
    /// Path to the client private key (PEM format).
    pub client_key: String,
    /// Optional CA certificate for server verification (PEM format).
    #[serde(default)]
    pub ca_cert: Option<String>,
    /// Verify server certificate (default: true). Set to false for dev only.
    #[serde(default = "default_true")]
    pub verify: bool,
}

/// Provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub api_key: String,
    pub base_url: String,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub rate_limit: Option<RateLimitConfig>,
    // Azure OpenAI specific fields
    #[serde(default)]
    pub deployment: Option<String>,
    #[serde(default)]
    pub api_version: Option<String>,
    // Google Vertex AI specific fields
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    // AWS Bedrock specific fields
    #[serde(default)]
    pub access_key: Option<String>,
    #[serde(default)]
    pub secret_key: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    // Connection pool settings
    #[serde(default)]
    pub connection_pool: Option<ConnectionPoolConfig>,
    // mTLS settings
    #[serde(default)]
    pub tls: Option<MtlsConfig>,
}

/// Rate limiting configuration for a provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub requests_per_minute: Option<u32>,
    pub tokens_per_minute: Option<u32>,
}

/// Routing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    pub default_provider: String,
    #[serde(default)]
    pub fallback_providers: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── ServerConfig ───────────────────────────────────────────────

    #[test]
    fn server_config_serde_roundtrip() {
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 3000,
            workers: 8,
            tls: TlsConfig::default(),
            http2: Http2Config::default(),
            http3: Http3Config::default(),
            limits: ConnectionLimits::default(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: ServerConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.host, "127.0.0.1");
        assert_eq!(decoded.port, 3000);
        assert_eq!(decoded.workers, 8);
        assert!(!decoded.tls.enabled);
    }

    #[test]
    fn server_config_partial_json_uses_defaults() {
        let json = r#"{"host": "localhost"}"#;
        let cfg: ServerConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.host, "localhost");
        assert_eq!(cfg.port, 8080); // default
        assert!(cfg.workers >= 1); // default from available_parallelism or 4
        assert!(!cfg.tls.enabled); // default
    }

    // ── TlsConfig ─────────────────────────────────────────────────

    #[test]
    fn tls_config_default_is_disabled() {
        let cfg = TlsConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.cert_file.is_none());
        assert!(cfg.key_file.is_none());
        assert!(cfg.certificates.is_empty());
    }

    #[test]
    fn tls_config_serde_roundtrip() {
        let cfg = TlsConfig {
            enabled: true,
            cert_file: Some("/etc/tls/cert.pem".into()),
            key_file: Some("/etc/tls/key.pem".into()),
            certificates: vec![TlsCertificateConfig {
                domains: vec!["api.example.com".into()],
                cert_file: "/etc/tls/api.pem".into(),
                key_file: "/etc/tls/api-key.pem".into(),
            }],
            alpn_protocols: vec!["h2".into()],
            acme: AcmeConfig::default(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: TlsConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.enabled);
        assert_eq!(decoded.cert_file.as_deref(), Some("/etc/tls/cert.pem"));
        assert_eq!(decoded.key_file.as_deref(), Some("/etc/tls/key.pem"));
        assert_eq!(decoded.certificates.len(), 1);
        assert_eq!(decoded.certificates[0].domains, vec!["api.example.com"]);
    }

    #[test]
    fn tls_config_partial_json_uses_defaults() {
        let json = r#"{"enabled": true, "cert_file": "/cert.pem", "key_file": "/key.pem"}"#;
        let cfg: TlsConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.enabled);
        assert!(cfg.certificates.is_empty()); // default
    }

    #[test]
    fn server_config_with_tls_serde_roundtrip() {
        let json = r#"{
            "host": "0.0.0.0",
            "port": 8443,
            "workers": 4,
            "tls": {
                "enabled": true,
                "cert_file": "/etc/tls/cert.pem",
                "key_file": "/etc/tls/key.pem"
            }
        }"#;
        let cfg: ServerConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.tls.enabled);
        assert_eq!(cfg.port, 8443);
    }

    // ── ProviderConfig ─────────────────────────────────────────────

    #[test]
    fn provider_config_serde_roundtrip() {
        let cfg = ProviderConfig {
            api_key: "sk-abc".into(),
            base_url: "https://api.openai.com/v1".into(),
            models: vec!["gpt-4".into()],
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(60),
                tokens_per_minute: None,
            }),
            deployment: None,
            api_version: None,
            project: None,
            location: None,
            access_key: None,
            secret_key: None,
            region: None,
            connection_pool: None,
            tls: None,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: ProviderConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.api_key, "sk-abc");
        assert_eq!(decoded.models, vec!["gpt-4"]);
        assert!(decoded.rate_limit.is_some());
    }

    #[test]
    fn provider_config_optional_rate_limit() {
        let json = r#"{"api_key": "k", "base_url": "https://x.com"}"#;
        let cfg: ProviderConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.rate_limit.is_none());
        assert!(cfg.models.is_empty()); // default
    }

    // ── RoutingConfig ──────────────────────────────────────────────

    #[test]
    fn routing_config_defaults() {
        let json = r#"{"default_provider": "openai"}"#;
        let cfg: RoutingConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.default_provider, "openai");
        assert!(cfg.fallback_providers.is_empty());
    }

    #[test]
    fn routing_config_with_fallbacks() {
        let cfg = RoutingConfig {
            default_provider: "openai".into(),
            fallback_providers: vec!["anthropic".into(), "google".into()],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: RoutingConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.fallback_providers.len(), 2);
    }
}

// ── Http2Config ────────────────────────────────────────────────

#[test]
fn http2_config_default() {
    let cfg = Http2Config::default();
    assert!(cfg.enabled);
    assert_eq!(cfg.max_concurrent_streams, 100);
    assert_eq!(cfg.initial_window_size, 1048576);
}

#[test]
fn http2_config_serde_roundtrip() {
    let cfg = Http2Config {
        enabled: false,
        max_concurrent_streams: 50,
        initial_window_size: 524288,
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: Http2Config = serde_json::from_str(&json).unwrap();
    assert!(!decoded.enabled);
    assert_eq!(decoded.max_concurrent_streams, 50);
    assert_eq!(decoded.initial_window_size, 524288);
}

#[test]
fn http2_config_partial_json_uses_defaults() {
    let json = r#"{"enabled": false}"#;
    let cfg: Http2Config = serde_json::from_str(json).unwrap();
    assert!(!cfg.enabled);
    assert_eq!(cfg.max_concurrent_streams, 100); // default
    assert_eq!(cfg.initial_window_size, 1048576); // default
}

#[test]
fn tls_config_alpn_defaults() {
    let cfg = TlsConfig::default();
    assert_eq!(cfg.alpn_protocols, vec!["h2", "http/1.1"]);
}

#[test]
fn tls_config_alpn_roundtrip() {
    let json = r#"{"enabled": true, "cert_file": "/cert.pem", "key_file": "/key.pem", "alpn_protocols": ["h2"]}"#;
    let cfg: TlsConfig = serde_json::from_str(json).unwrap();
    assert_eq!(cfg.alpn_protocols, vec!["h2"]);
}

#[test]
fn http3_config_default() {
    let cfg = Http3Config::default();
    assert!(!cfg.enabled);
    assert_eq!(cfg.port, 8443);
    assert_eq!(cfg.max_idle_timeout, 30);
    assert_eq!(cfg.max_concurrent_streams, 100);
    assert_eq!(cfg.initial_max_data, 1048576);
    assert_eq!(cfg.initial_max_stream_data, 262144);
}

#[test]
fn http3_config_serde_roundtrip() {
    let cfg = Http3Config {
        enabled: true,
        port: 9443,
        max_idle_timeout: 60,
        max_concurrent_streams: 200,
        initial_max_data: 2097152,
        initial_max_stream_data: 524288,
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: Http3Config = serde_json::from_str(&json).unwrap();
    assert!(decoded.enabled);
    assert_eq!(decoded.port, 9443);
    assert_eq!(decoded.max_idle_timeout, 60);
}

#[test]
fn http3_config_partial_json_uses_defaults() {
    let json = r#"{"enabled": true}"#;
    let cfg: Http3Config = serde_json::from_str(json).unwrap();
    assert!(cfg.enabled);
    assert_eq!(cfg.port, 8443); // default
}

#[test]
fn acme_config_default() {
    let cfg = AcmeConfig::default();
    assert!(!cfg.enabled);
    assert!(cfg.email.is_none());
    assert!(cfg.domains.is_empty());
    assert_eq!(cfg.storage, "/etc/gateway/acme");
    assert_eq!(cfg.challenge, "http-01");
}

#[test]
fn acme_config_serde_roundtrip() {
    let cfg = AcmeConfig {
        enabled: true,
        email: Some("admin@example.com".to_string()),
        domains: vec!["api.example.com".to_string()],
        storage: "/var/lib/acme".to_string(),
        challenge: "tls-alpn-01".to_string(),
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: AcmeConfig = serde_json::from_str(&json).unwrap();
    assert!(decoded.enabled);
    assert_eq!(decoded.email.as_deref(), Some("admin@example.com"));
    assert_eq!(decoded.domains, vec!["api.example.com"]);
}

#[test]
fn tls_config_with_acme() {
    let json = r#"{
            "enabled": true,
            "cert_file": "/cert.pem",
            "key_file": "/key.pem",
            "acme": {
                "enabled": true,
                "email": "admin@example.com",
                "domains": ["api.example.com"]
            }
        }"#;
    let cfg: TlsConfig = serde_json::from_str(json).unwrap();
    assert!(cfg.acme.enabled);
    assert_eq!(cfg.acme.email.as_deref(), Some("admin@example.com"));
}

#[test]
fn connection_pool_config_default() {
    let cfg = ConnectionPoolConfig::default();
    assert_eq!(cfg.max_idle_per_host, 10);
    assert_eq!(cfg.max_idle_duration, 90);
    assert_eq!(cfg.max_connections, 100);
}

#[test]
fn connection_pool_config_serde_roundtrip() {
    let cfg = ConnectionPoolConfig {
        max_idle_per_host: 5,
        max_idle_duration: 60,
        max_connections: 50,
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: ConnectionPoolConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.max_idle_per_host, 5);
}

#[test]
fn provider_config_with_connection_pool() {
    let json = r#"{
            "api_key": "sk-test",
            "base_url": "https://api.openai.com/v1",
            "connection_pool": {
                "max_idle_per_host": 20,
                "max_connections": 200
            }
        }"#;
    let cfg: ProviderConfig = serde_json::from_str(json).unwrap();
    let pool = cfg.connection_pool.unwrap();
    assert_eq!(pool.max_idle_per_host, 20);
    assert_eq!(pool.max_connections, 200);
}

#[test]
fn provider_config_with_mtls() {
    let json = r#"{
            "api_key": "sk-test",
            "base_url": "https://api.openai.com/v1",
            "tls": {
                "client_cert": "/etc/tls/client.pem",
                "client_key": "/etc/tls/client-key.pem"
            }
        }"#;
    let cfg: ProviderConfig = serde_json::from_str(json).unwrap();
    let tls = cfg.tls.unwrap();
    assert_eq!(tls.client_cert, "/etc/tls/client.pem");
    assert!(tls.verify); // default
}

#[test]
fn connection_limits_default() {
    let cfg = ConnectionLimits::default();
    assert_eq!(cfg.max_connections, 0);
    assert_eq!(cfg.max_connections_per_ip, 0);
    assert_eq!(cfg.max_concurrent_requests, 0);
}

#[test]
fn connection_limits_serde_roundtrip() {
    let cfg = ConnectionLimits {
        max_connections: 10000,
        max_connections_per_ip: 100,
        max_concurrent_requests: 1000,
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: ConnectionLimits = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.max_connections, 10000);
    assert_eq!(decoded.max_connections_per_ip, 100);
    assert_eq!(decoded.max_concurrent_requests, 1000);
}

#[test]
fn server_config_with_limits() {
    let json = r#"{
            "host": "0.0.0.0",
            "port": 8080,
            "workers": 4,
            "limits": {
                "max_connections": 10000,
                "max_connections_per_ip": 100
            }
        }"#;
    let cfg: ServerConfig = serde_json::from_str(json).unwrap();
    assert_eq!(cfg.limits.max_connections, 10000);
    assert_eq!(cfg.limits.max_connections_per_ip, 100);
    assert_eq!(cfg.limits.max_concurrent_requests, 0); // default
}
