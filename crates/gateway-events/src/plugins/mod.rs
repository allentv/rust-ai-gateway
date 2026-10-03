pub mod alerting;
pub mod audit_logger;
pub mod cache_warmer;
pub mod header_injection;
pub mod metrics_exporter;
pub mod provider_health_monitor;

pub use alerting::AlertingPlugin;
pub use audit_logger::{AuditLoggerPlugin, AuditSink};
pub use cache_warmer::CacheWarmerPlugin;
pub use header_injection::HeaderInjectionPlugin;
pub use metrics_exporter::MetricsExporterPlugin;
pub use provider_health_monitor::ProviderHealthMonitorPlugin;

use std::sync::Arc;

use crate::plugin::Plugin;

/// Creates all built-in plugins, returned as (name, Arc<dyn Plugin>) pairs.
///
/// Plugins are returned in default priority order (lower priority = earlier execution).
pub fn create_builtin_plugins() -> Vec<(String, Arc<dyn Plugin>)> {
    vec![
        (
            "header-injection".into(),
            Arc::new(HeaderInjectionPlugin::new()) as Arc<dyn Plugin>,
        ),
        ("audit-logger".into(), Arc::new(AuditLoggerPlugin::new())),
        (
            "metrics-exporter".into(),
            Arc::new(MetricsExporterPlugin::new()),
        ),
        ("alerting".into(), Arc::new(AlertingPlugin::new())),
        (
            "provider-health-monitor".into(),
            Arc::new(ProviderHealthMonitorPlugin::new()),
        ),
        ("cache-warmer".into(), Arc::new(CacheWarmerPlugin::new())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EventType;

    #[test]
    fn builtin_plugins_are_created() {
        let plugins = create_builtin_plugins();
        assert_eq!(plugins.len(), 6);
        let names: Vec<&str> = plugins.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"header-injection"));
        assert!(names.contains(&"audit-logger"));
        assert!(names.contains(&"metrics-exporter"));
        assert!(names.contains(&"alerting"));
        assert!(names.contains(&"provider-health-monitor"));
        assert!(names.contains(&"cache-warmer"));
    }

    #[test]
    fn builtin_plugins_have_unique_names() {
        let plugins = create_builtin_plugins();
        let mut names: Vec<&str> = plugins.iter().map(|(n, _)| n.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 6);
    }

    #[test]
    fn builtin_plugins_have_valid_subscriptions() {
        let plugins = create_builtin_plugins();
        for (name, plugin) in &plugins {
            let events = plugin.subscribed_events();
            assert!(!events.is_empty(), "{} has no subscribed events", name);
            // All events must be valid EventType variants
            for event in &events {
                assert!(matches!(
                    event,
                    EventType::RequestReceived
                        | EventType::RequestForwarded
                        | EventType::ResponseReceived
                        | EventType::ResponseSent
                        | EventType::ErrorOccurred
                        | EventType::ProviderAdded
                        | EventType::ProviderRemoved
                        | EventType::ProviderHealthChanged
                        | EventType::ConfigReloaded
                        | EventType::CacheHit
                        | EventType::CacheMiss
                        | EventType::RateLimitExceeded
                ));
            }
        }
    }
}
