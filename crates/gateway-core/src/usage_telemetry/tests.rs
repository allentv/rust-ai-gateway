use gateway_config::schema::{FeatureTrackingConfig, UsageTelemetryConfig};

use super::*;

pub(crate) fn test_config(enabled: bool) -> UsageTelemetryConfig {
    UsageTelemetryConfig {
        enabled,
        flush_interval_secs: 60,
        retention_days: 90,
        features: vec![FeatureTrackingConfig {
            name: "new_streaming".to_string(),
            track_usage: true,
            track_adoption: false,
        }],
        vendor_endpoint: Default::default(),
    }
}

#[tokio::test]
async fn test_disabled_telemetry_records_nothing() {
    let telemetry = UsageTelemetry::new(&test_config(false));

    telemetry.record_request("openai", 100, 50).await;
    telemetry.record_error("openai").await;
    telemetry.record_feature("new_streaming").await;

    let stats = telemetry.stats().await;
    assert!(!stats.enabled);
    assert!(stats.provider_usage.is_empty());
    assert!(stats.features.is_empty());
}

#[tokio::test]
async fn test_record_request_aggregates() {
    let telemetry = UsageTelemetry::new(&test_config(true));

    telemetry.record_request("openai", 100, 50).await;
    telemetry.record_request("openai", 200, 100).await;
    telemetry.record_request("anthropic", 50, 25).await;

    let stats = telemetry.stats().await;
    assert!(stats.enabled);

    let openai = stats.provider_usage.get("openai").unwrap();
    assert_eq!(openai.request_count, 2);
    assert_eq!(openai.prompt_tokens, 300);
    assert_eq!(openai.completion_tokens, 150);
    assert_eq!(openai.total_tokens, 450);

    let anthropic = stats.provider_usage.get("anthropic").unwrap();
    assert_eq!(anthropic.request_count, 1);
    assert_eq!(anthropic.total_tokens, 75);
}

#[tokio::test]
async fn test_record_error() {
    let telemetry = UsageTelemetry::new(&test_config(true));

    telemetry.record_request("openai", 10, 5).await;
    telemetry.record_error("openai").await;
    telemetry.record_error("openai").await;

    let stats = telemetry.stats().await;
    let openai = stats.provider_usage.get("openai").unwrap();
    assert_eq!(openai.error_count, 2);
}

#[tokio::test]
async fn test_feature_tracking() {
    let telemetry = UsageTelemetry::new(&test_config(true));

    telemetry.record_feature("new_streaming").await;
    telemetry.record_feature("new_streaming").await;
    telemetry.record_feature_error("new_streaming").await;

    let stats = telemetry.stats().await;
    let feature = stats.features.get("new_streaming").unwrap();
    assert_eq!(feature.request_count, 2);
    assert_eq!(feature.error_count, 1);
}

#[tokio::test]
async fn test_daily_breakdown() {
    let telemetry = UsageTelemetry::new(&test_config(true));

    telemetry.record_request("openai", 100, 50).await;
    telemetry.record_request("anthropic", 200, 100).await;

    let stats = telemetry.stats().await;
    assert_eq!(stats.daily.len(), 1);

    let today = &stats.daily[0];
    assert_eq!(today.total_requests, 2);
    assert_eq!(today.total_tokens, 450);
    assert!(today.providers.contains_key("openai"));
    assert!(today.providers.contains_key("anthropic"));
}

#[tokio::test]
async fn test_stats_empty_when_no_data() {
    let telemetry = UsageTelemetry::new(&test_config(true));

    let stats = telemetry.stats().await;
    assert!(stats.enabled);
    assert!(stats.provider_usage.is_empty());
    assert!(stats.daily.is_empty());
    assert!(stats.features.is_empty());
}
