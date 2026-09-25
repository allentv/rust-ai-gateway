# Local Observability Stack

## Purpose

Full local observability pipeline (metrics, logs, traces) with load generation, customer scenario replay, and E2E test harness — enabling issue replication from customer-provided trace stacks and automated behavioral validation.

## Requirements

### Requirement: Observability stack deployment
The repository MUST provide a docker-compose file that deploys: OTel Collector, Prometheus, Grafana (with pre-loaded gateway dashboard), Loki, and Tempo — all wired to receive OTLP from the gateway. The stack MUST start with a single command and be ready to receive telemetry within 60 seconds.

#### Scenario: Stack starts and accepts OTLP
- **WHEN** the observability docker-compose is started
- **THEN** the OTel Collector, Prometheus, Grafana, Loki, and Tempo services are healthy and the Collector accepts OTLP on its configured ports

#### Scenario: Grafana datasources pre-configured
- **WHEN** Grafana starts from the provisioned config
- **THEN** Prometheus, Loki, and Tempo datasources are available and the gateway dashboard is loaded

### Requirement: Local K8s cluster
The repository MUST provide scripts to create and destroy a local k3d cluster with the gateway Helm chart deployed, mock-provider configured, and observability stack connected. The cluster MUST work offline (no external provider connectivity required).

#### Scenario: Cluster starts with gateway
- **WHEN** the k3d-up script runs
- **THEN** a k3d cluster exists with the gateway Deployment running, mock-provider answering requests, and `/health` and `/ready` returning success

#### Scenario: Cluster destroyed cleanly
- **WHEN** the k3d-down script runs
- **THEN** the k3d cluster and all associated resources are removed

### Requirement: Load generation
The repository MUST provide a load testing tool (k6) with configurable scenarios: constant rate, ramp-up, and spike patterns. Load test results MUST be pushed to Prometheus for dashboard visibility.

#### Scenario: Constant rate load
- **WHEN** a constant-rate load test is started against the gateway
- **THEN** requests are sent at the configured rate and Prometheus shows the corresponding metrics (request count, latency, error rate)

#### Scenario: Spike test
- **WHEN** a spike load test is started
- **THEN** traffic ramps from baseline to peak and back, and HPA scales pods in response

### Requirement: Scenario replay
The repository MUST provide a tool to ingest customer-provided trace and log dumps (OTLP JSON, Loki export format, Tempo JSON) into the local observability stack for dashboard exploration and debugging.

#### Scenario: Ingest OTLP trace dump
- **WHEN** a customer-provided OTLP JSON trace file is passed to the replay tool
- **THEN** the traces are loaded into Tempo and visible in Grafana's trace explorer

#### Scenario: Ingest log dump
- **WHEN** a customer-provided log export is passed to the replay tool
- **THEN** the logs are loaded into Loki and queryable in Grafana's explore view

### Requirement: E2E test harness
The repository MUST provide an E2E test framework that spins up the full stack (gateway + observability), fires requests, and asserts on metrics, traces, and logs via Prometheus/Grafana APIs. Tests MUST be runnable with a single command and MUST tear down the stack on completion.

#### Scenario: E2E test validates request metrics
- **WHEN** an E2E test sends N requests to the gateway
- **THEN** Prometheus contains N request count records for the corresponding provider within 30 seconds

#### Scenario: E2E test validates trace propagation
- **WHEN** an E2E test sends a request with a trace header
- **THEN** Tempo contains a trace span matching the request within 30 seconds

#### Scenario: E2E test validates log emission
- **WHEN** an E2E test sends a request that triggers an error
- **THEN** Loki contains a log entry with the error within 30 seconds
