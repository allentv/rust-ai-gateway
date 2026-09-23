//! Shared test helpers for telemetry tests.

use std::collections::HashMap;

use gateway_config::schema::TelemetryConfig;

/// Build a disabled `TelemetryConfig` for testing.
pub(crate) fn disabled_config(service_name: &str) -> TelemetryConfig {
    TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: service_name.to_string(),
        protocol: "grpc".to_string(),
        headers: HashMap::new(),
    }
}

/// Build a disabled `TelemetryConfig` with custom protocol and headers.
pub(crate) fn disabled_config_with_headers(service_name: &str) -> TelemetryConfig {
    let mut headers = HashMap::new();
    headers.insert("Authorization".to_string(), "Bearer secret".to_string());
    TelemetryConfig {
        enabled: false,
        endpoint: None,
        service_name: service_name.to_string(),
        protocol: "http".to_string(),
        headers,
    }
}
