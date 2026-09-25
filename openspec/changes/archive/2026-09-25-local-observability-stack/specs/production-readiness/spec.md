## MODIFIED Requirements

### Requirement: CI/CD pipeline
GitHub Actions MUST run on push to main/develop and on pull requests: build, test, clippy with `-D warnings`, and `fmt --check`.
CI MUST run the k8s deployment smoke test so deployment regressions are caught on every push and pull request.
A release workflow MUST build the release binary, create a GitHub release, and publish to a Docker registry on version tag push.

#### Scenario: CI runs on push and PR
- **WHEN** code is pushed to main/develop or a PR is opened
- **THEN** CI runs build, test, clippy, fmt checks, and the k8s deployment smoke test

#### Scenario: Release on version tag
- **WHEN** a `v*` tag is pushed
- **THEN** the release workflow builds the binary, creates a GitHub release, and publishes to Docker

### Requirement: E2E testing
The repository MUST provide an E2E test harness that spins up the gateway in a local K8s cluster with full observability, executes test scenarios, and validates outcomes via observability APIs. E2E tests MUST be runnable locally and in CI.

#### Scenario: E2E tests pass locally
- **WHEN** the E2E test command is run on a developer machine with k3d installed
- **THEN** the full stack starts, tests execute, assertions pass, and the stack is torn down

#### Scenario: E2E tests catch regressions
- **WHEN** a code change breaks request handling or telemetry emission
- **THEN** the E2E test harness detects the failure via metrics/traces/logs assertions
