use serde::{Deserialize, Serialize};

/// Audit log configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogConfig {
    /// Enable audit logging (default: false).
    #[serde(default)]
    pub enabled: bool,
    /// Retention period in days (default: 90).
    #[serde(default = "default_audit_retention_days")]
    pub retention_days: u32,
    /// Where audit records are written (default: storage backend).
    #[serde(default)]
    pub sink: AuditSink,
}

impl Default for AuditLogConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            retention_days: default_audit_retention_days(),
            sink: AuditSink::default(),
        }
    }
}

fn default_audit_retention_days() -> u32 {
    90
}

/// Audit log sink destination.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSink {
    /// Durable storage backend (default).
    #[default]
    Storage,
    /// Standard output.
    Stdout,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── AuditLogConfig ─────────────────────────────────────────────

    #[test]
    fn audit_log_config_defaults() {
        let cfg = AuditLogConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.retention_days, 90);
        assert_eq!(cfg.sink, AuditSink::Storage);
    }

    #[test]
    fn audit_log_config_partial_json_uses_defaults() {
        let json = r#"{"enabled": true}"#;
        let cfg: AuditLogConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.retention_days, 90); // default
        assert_eq!(cfg.sink, AuditSink::Storage); // default
    }

    #[test]
    fn audit_log_config_serde_roundtrip() {
        let cfg = AuditLogConfig {
            enabled: true,
            retention_days: 30,
            sink: AuditSink::Stdout,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: AuditLogConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.enabled);
        assert_eq!(decoded.retention_days, 30);
        assert_eq!(decoded.sink, AuditSink::Stdout);
    }

    // ── AuditSink ──────────────────────────────────────────────────

    #[test]
    fn audit_sink_serde_names() {
        let storage: AuditSink = serde_json::from_str(r#""storage""#).unwrap();
        assert_eq!(storage, AuditSink::Storage);
        let stdout: AuditSink = serde_json::from_str(r#""stdout""#).unwrap();
        assert_eq!(stdout, AuditSink::Stdout);
    }

    #[test]
    fn audit_sink_default_is_storage() {
        assert_eq!(AuditSink::default(), AuditSink::Storage);
    }
}
