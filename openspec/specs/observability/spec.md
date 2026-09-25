# Observability

## Purpose
Provide structured logging, distributed tracing, and metrics via OpenTelemetry so request behavior, latency, token usage, and error rates are observable and can be surfaced in dashboards.

## Requirements

### Requirement: Structured logging
- The gateway MUST use `tracing` for logging with an env-filtered subscriber in the API binary.

#### Scenario: Logs emitted via tracing
- **WHEN** the server handles requests
- **THEN** structured log lines are emitted through the tracing subscriber, filtered by env filter

### Requirement: Automatic tracing
- The axum server MUST apply a `TraceLayer` for HTTP request logging.
- The telemetry middleware MUST trace incoming requests and outgoing provider requests.

#### Scenario: HTTP requests traced
- **WHEN** a request enters the server
- **THEN** a trace span is created covering the incoming request and the outgoing provider call

### Requirement: OpenTelemetry telemetry setup
- The gateway MUST provide telemetry initialization from `TelemetryConfig`.
- It MUST expose a tracer and a meter.
- `main.rs` MUST initialize telemetry on startup.

#### Scenario: Telemetry initialized from config
- **WHEN** the API binary starts with telemetry enabled
- **THEN** tracing and metrics are initialized from `TelemetryConfig`

### Requirement: Metrics
- The gateway MUST record metrics: request count per provider, token usage per provider, latency per provider, and error rate per provider.

#### Scenario: Metrics recorded
- **WHEN** requests are handled
- **THEN** request counts, token usage, latency, and error rate metrics are recorded per provider

### Requirement: Dashboards
- The gateway MUST provide a Grafana dashboard surfacing OpenTelemetry usage data: request count over time, token usage over time, latency over time, error rate over time, and provider-specific metrics. The dashboard MUST be pre-loaded in the local observability stack via Grafana provisioning.

#### Scenario: Dashboard data available
- **WHEN** OpenTelemetry data is exported to a backend
- **THEN** a Grafana dashboard visualizes request, token, latency, and error metrics

#### Scenario: Dashboard pre-loaded locally
- **WHEN** the local observability stack starts
- **THEN** the Grafana instance contains the gateway dashboard with all panels functional and data flowing from Prometheus