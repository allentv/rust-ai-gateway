# Usage Telemetry

## Purpose
Provide opt-in anonymized usage reporting and per-feature usage tracking for on-premise enterprise deployments. Usage data is aggregated, PII-free, and controlled by the enterprise — sent to a vendor endpoint only by explicit configuration.

---

## Status

| Requirement | Status |
|---|---|
| Anonymized usage telemetry | ✅ Implemented |
| Vendor endpoint sending | ✅ Implemented |
| Feature usage tracking | ✅ Implemented (request/error counts; adoption rate stubbed) |
| Local file storage | ❌ Not implemented |
| PostgreSQL/ClickHouse/S3/OTLP backends | ❌ Not implemented |
| User count, team count | ❌ Not implemented |
| Weekly/monthly aggregation | ❌ Not implemented |
| Model usage tracking | ❌ Not implemented |
| Anonymize config field | ❌ Not implemented |

---

## Design Principles

1. **Opt-in telemetry** - Usage reporting is explicitly enabled by the enterprise
2. **Privacy-compliant** - Anonymized data, no PII, enterprise controls data flow

---

## Requirements

### Requirement: Anonymized usage telemetry
- The gateway MUST send anonymized usage telemetry to a vendor-controlled endpoint by default.
- Usage telemetry MUST be aggregated and anonymized (no PII).
- Usage telemetry MUST include: feature usage counts, provider usage, model usage, and error rates.
- Enterprises MUST be able to disable telemetry or configure their own endpoint.
- Telemetry MUST be used for product consultations, sales, and contract renewals.
- Telemetry MUST NOT contain any personally identifiable information (PII).

#### Storage Options (enterprise-configured)

| Storage | Use Case | Dependencies | Query Support | Internal/External |
|---------|----------|--------------|---------------|-------------------|
| **Vendor endpoint** | Default telemetry for product intelligence | None | Vendor dashboard | External (vendor) |
| **Local file** | On-prem backup, no dependencies | None | Basic file parsing | Internal only |
| **PostgreSQL** | Enterprise with existing DB | PostgreSQL | SQL queries | Internal or external |
| **ClickHouse** | Fast analytics, high volume | ClickHouse | SQL queries | Internal or external |
| **RustFS/S3** | Object storage, long-term | RustFS/S3 | API queries | Internal or external |
| **OpenTelemetry** | OTLP export to existing backend | OTLP collector | Vendor-dependent | Internal or external |

**Important**: Usage telemetry is enabled by default and sends anonymized data to the vendor endpoint. Enterprises can disable telemetry or configure their own endpoint. No PII is ever sent.

```yaml
usage_telemetry:
  enabled: true  # Enabled by default (anonymized)
  anonymize: true  # Anonymize all user data
  
  # Vendor endpoint (default, for product intelligence)
  vendor_endpoint:
    enabled: true
    url: "https://telemetry.example.com/v1/usage"
    api_key: "${USAGE_TELEMETRY_API_KEY}"  # Enterprise provides API key
  
  # Optional: local storage backup
  local:
    enabled: false
    path: "/var/lib/gateway/telemetry"
    retention_days: 90
  
  # Optional: enterprise-controlled endpoints
  storage:
    postgresql:
      enabled: false
      url: "${DATABASE_URL}"
      table: "gateway_usage"
    clickhouse:
      enabled: false
      url: "http://clickhouse:8123"
      database: "gateway"
    rustfs:
      enabled: false
      bucket: "gateway-telemetry"
      prefix: "usage/"
    otlp:
      enabled: false
      endpoint: "http://localhost:4317"
  
  # Features to track
  features:
    - name: "new_streaming_protocol"
      track_usage: true
      track_adoption: true
    
    - name: "advanced_rate_limiting"
      track_usage: true
      track_adoption: false
  
  # Retention
  retention:
    days: 90
```

#### Scenario: Usage telemetry enabled by default
- **WHEN** gateway starts with default config
- **THEN** anonymized usage telemetry is sent to vendor endpoint

#### Scenario: Usage telemetry disabled
- **WHEN** enterprise disables telemetry in config
- **THEN** no usage data is collected or exported

#### Scenario: Usage telemetry to vendor endpoint
- **WHEN** telemetry is enabled with vendor endpoint
- **THEN** anonymized usage data is sent to vendor for product intelligence

#### Scenario: Enterprise uses own endpoint
- **WHEN** enterprise configures own endpoint
- **THEN** telemetry is sent to enterprise-controlled endpoint

#### Scenario: Local storage backup
- **WHEN** enterprise enables local storage
- **THEN** usage data is also stored locally for audit/review

### Requirement: Feature usage tracking
- The gateway MUST track usage for each feature flag.
- Usage MUST include: request count, user count, team count, and error count.
- Usage MUST be aggregated per day, week, and month.
- Usage MUST be queryable via API.

```rust
pub struct FeatureUsage {
    pub flag_name: String,
    pub request_count: u64,
    pub user_count: u64,
    pub team_count: u64,
    pub error_count: u64,
    pub adoption_rate: f64,  // percentage of users using the feature
    pub period: String,      // "day", "week", "month"
}
```

#### Scenario: Feature usage tracked
- **WHEN** a feature flag is evaluated
- **THEN** usage is tracked for that feature

#### Scenario: Feature adoption rate
- **WHEN** a feature is enabled
- **THEN** the adoption rate is calculated as percentage of users

#### Scenario: Feature usage query
- **WHEN** an admin queries feature usage
- **THEN** the gateway returns usage metrics for the feature