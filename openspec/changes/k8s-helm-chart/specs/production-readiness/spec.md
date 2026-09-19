## MODIFIED Requirements

### Requirement: Kubernetes deployment
- The gateway MUST ship a Helm chart (`helm/`) that deploys the gateway: Deployment (configured with `/health` and `/ready` probes), Service, ConfigMap, Secret, and optional HorizontalPodAutoscaler.
- Chart values MUST control: container image and tag, provider API keys, listener port, replica count, resource requests/limits, probe settings, and whether HPA and ingress are enabled.
- When ingress is enabled, the chart MUST create Kubernetes Gateway API resources (`Gateway` and `HTTPRoute`) that target no specific controller implementation: the `GatewayClass` controller name MUST be configurable via value, so the resources work with any conformant implementation the cluster already runs (e.g. Envoy Gateway or a minimal Istio install) or with one the chart can install.
- The chart MUST install into an offline local k8s cluster with providers pointed at the bundled mock provider (no external provider connectivity required).
- The repository MUST ship a k8s smoke test that installs the chart into a local cluster and verifies `/health`, `/ready`, and a chat completion round-trip through the Service.

#### Scenario: K8s manifests present
- **WHEN** the repository is inspected
- **THEN** a Helm chart (`helm/`) is available that renders the gateway Deployment, Service, ConfigMap, and Secret

#### Scenario: Chart renders with default values
- **WHEN** `helm template` renders the chart with default values
- **THEN** it produces Deployment, Service, ConfigMap, and Secret resources for the gateway

#### Scenario: Smoke test passes offline against mock provider
- **WHEN** the smoke test installs the chart into a local cluster with mock-provider configuration
- **THEN** `/health` and `/ready` return success and a chat completion round-trip through the Service returns a valid response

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