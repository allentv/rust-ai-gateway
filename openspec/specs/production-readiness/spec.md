# Production Readiness

## Purpose
Make the gateway reliable and deployable: graceful shutdown, health/readiness probes, comprehensive error handling, containerization, CI/CD, and complete documentation.

## Requirements

### Requirement: Graceful shutdown
- The gateway API MUST handle SIGTERM and SIGINT via `shutdown_signal()` and `axum::serve().with_graceful_shutdown()`.

#### Scenario: Graceful shutdown triggered
- **WHEN** SIGTERM or SIGINT is received
- **THEN** the server shuts down gracefully, completing in-flight requests

### Requirement: Readiness probe
- The gateway MUST expose `GET /ready` checking provider connectivity for readiness.
- It MUST return `200 OK` when providers are available and `503 Service Unavailable` when unreachable.

#### Scenario: Providers available
- **WHEN** all configured providers are reachable
- **THEN** GET /ready returns 200

#### Scenario: Providers unreachable
- **WHEN** configured providers are unreachable
- **THEN** GET /ready returns 503

### Requirement: Comprehensive error handling
- `GatewayError` MUST expose `is_retryable()`, `status_code()`, `error_type()`, and `log_message()` methods.
- Providers MUST return proper `GatewayError` variants for HTTP, JSON parsing, network, and timeout errors.
- Chat handlers MUST handle request parsing, provider, and streaming errors with mapped HTTP status codes.

#### Scenario: Retryable error identified
- **WHEN** a transient error (e.g. timeout, network) occurs
- **THEN** `is_retryable()` returns true

### Requirement: Docker deployment
- The gateway MUST ship a multi-stage `Dockerfile` building the release binary and running it in a minimal image, exposing port 8080 and copying the default config.
- A `docker-compose.yml` MUST define the gateway service plus Redis (caching) and PostgreSQL (API keys) with volumes, networks, and health checks.

#### Scenario: Docker image builds
- **WHEN** the Dockerfile is built
- **THEN** a minimal image is produced containing the release binary, default config, and exposed port 8080

### Requirement: Kubernetes deployment
- The gateway MUST ship Kubernetes manifests: `deployment.yaml`, `service.yaml`, `configmap.yaml`, `secret.yaml`, `ingress.yaml`, and `hpa.yaml`.

#### Scenario: K8s manifests present
- **WHEN** the k8s manifests directory exists
- **THEN** deployment, service, configmap, secret, ingress, and hpa manifests are available

### Requirement: CI/CD pipeline
- GitHub Actions MUST run on push to main/develop and on pull requests: build, test, clippy with `-D warnings`, and `fmt --check`.
- CI MUST run the k8s deployment smoke test so deployment regressions are caught on every push and pull request.
- A release workflow MUST build the release binary, create a GitHub release, and publish to a Docker registry on version tag push.

#### Scenario: CI runs on push and PR
- **WHEN** code is pushed to main/develop or a PR is opened
- **THEN** CI runs build, test, clippy, fmt checks, and the k8s deployment smoke test

#### Scenario: Release on version tag
- **WHEN** a `v*` tag is pushed
- **THEN** the release workflow builds the binary, creates a GitHub release, and publishes to Docker

### Requirement: Documentation
- The repository MUST include: `README.md` (overview, install, usage, config, API, contributing), `CONTRIBUTING.md`, `docs/api-reference.md`, `docs/configuration.md`, and `docs/providers.md`.

#### Scenario: Documentation files present
- **WHEN** the repository is inspected
- **THEN** README, CONTRIBUTING, and the API/configuration/providers docs exist

### Requirement: Integration tests
- The API crate MUST have integration tests covering: non-streaming and streaming chat completions, health, models, error handling, rate limiting (429), caching (hit/miss), and authentication (401).
- Tests MUST use mock providers and mock HTTP servers with helper functions for requests, responses, and configuration.

#### Scenario: API integration tests pass
- **WHEN** the API integration test suite runs
- **THEN** chat (streaming and non-streaming), health, models, error, rate limit, cache, and auth scenarios all pass against mock servers

### Requirement: E2E testing
The repository MUST provide an E2E test harness that spins up the gateway in a local K8s cluster with full observability, executes test scenarios, and validates outcomes via observability APIs. E2E tests MUST be runnable locally and in CI.

#### Scenario: E2E tests pass locally
- **WHEN** the E2E test command is run on a developer machine with k3d installed
- **THEN** the full stack starts, tests execute, assertions pass, and the stack is torn down

#### Scenario: E2E tests catch regressions
- **WHEN** a code change breaks request handling or telemetry emission
- **THEN** the E2E test harness detects the failure via metrics/traces/logs assertions