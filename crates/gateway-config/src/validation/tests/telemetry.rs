//! Tests for TelemetryConfig defaults and serialization.

/// Default TelemetryConfig has grpc protocol and empty headers.
#[test]
fn test_telemetry_config_defaults() {
    let config = crate::schema::TelemetryConfig::default();
    assert!(!config.enabled);
    assert!(config.endpoint.is_none());
    assert_eq!(config.service_name, "ai-gateway");
    assert_eq!(config.protocol, "grpc");
    assert!(config.headers.is_empty());
}

/// TelemetryConfig round-trips through YAML with protocol and headers.
#[test]
fn test_telemetry_config_round_trip() {
    let yaml = r#"
enabled: true
endpoint: "http://collector:4317"
service_name: "my-gw"
protocol: "http"
headers:
  Authorization: "Bearer token123"
  X-Scope-OrgID: "tenant1"
"#;
    let config: crate::schema::TelemetryConfig = serde_yaml::from_str(yaml).unwrap();
    assert!(config.enabled);
    assert_eq!(config.endpoint.as_deref(), Some("http://collector:4317"));
    assert_eq!(config.service_name, "my-gw");
    assert_eq!(config.protocol, "http");
    assert_eq!(config.headers["Authorization"], "Bearer token123");
    assert_eq!(config.headers["X-Scope-OrgID"], "tenant1");

    // Round-trip: serialize back and deserialize
    let serialized = serde_yaml::to_string(&config).unwrap();
    let deserialized: crate::schema::TelemetryConfig = serde_yaml::from_str(&serialized).unwrap();
    assert_eq!(deserialized.protocol, "http");
    assert_eq!(deserialized.headers.len(), 2);
}

/// Absent protocol and headers fields fall back to defaults when deserialized.
#[test]
fn test_telemetry_config_absent_fields_use_defaults() {
    let yaml = r#"
enabled: true
endpoint: "http://localhost:4317"
"#;
    let config: crate::schema::TelemetryConfig = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(config.protocol, "grpc");
    assert!(config.headers.is_empty());
}
