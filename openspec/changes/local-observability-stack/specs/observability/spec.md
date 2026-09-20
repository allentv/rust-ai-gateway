## MODIFIED Requirements

### Requirement: Dashboards
The gateway MUST provide a Grafana dashboard surfacing OpenTelemetry usage data: request count over time, token usage over time, latency over time, error rate over time, and provider-specific metrics. The dashboard MUST be pre-loaded in the local observability stack via Grafana provisioning.

#### Scenario: Dashboard data available
- **WHEN** OpenTelemetry data is exported to a backend
- **THEN** a Grafana dashboard visualizes request, token, latency, and error metrics

#### Scenario: Dashboard pre-loaded locally
- **WHEN** the local observability stack starts
- **THEN** the Grafana instance contains the gateway dashboard with all panels functional and data flowing from Prometheus
