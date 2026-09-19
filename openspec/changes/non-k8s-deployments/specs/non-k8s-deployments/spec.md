## Purpose

Defines the runtime contract for deploying the gateway outside Kubernetes: serverless containers and static instances, starting with AWS (Fargate/ECS, EC2) and generalizing to Cloud Run/ACI. Covers port resolution, stateless operation, env-driven configuration, lifecycle probes, and multi-instance semantics so platform operators get a supported, verified run story.

## ADDED Requirements

### Requirement: Port resolution honors standard PORT env var
- The gateway MUST listen on the port given by the `PORT` environment variable when it is set, overriding any configured port.
- When `PORT` is absent, the configured port MUST be used unchanged (backward compatible).

#### Scenario: PORT env var overrides configured port
- **WHEN** the gateway starts with `PORT=9000` set and a configuration declaring port 8080
- **THEN** the gateway listens on port 9000

#### Scenario: No PORT env var uses configured port
- **WHEN** the gateway starts with no `PORT` env var and a configuration declaring port 8080
- **THEN** the gateway listens on port 8080

### Requirement: Stateless operation
- The gateway MUST run with no writable local filesystem: configuration is read-only, the response cache is in-memory, and telemetry storage is remote (S3-compatible).
- The gateway MUST NOT create local files at runtime when telemetry storage is configured.

#### Scenario: Read-only filesystem deployment
- **WHEN** the gateway runs with a read-only configuration mount and remote telemetry storage enabled
- **THEN** the gateway serves requests and stores telemetry remotely without local writes

### Requirement: Env-driven configuration
- All runtime-sensitive values (provider API keys, secrets) MUST be configurable through `${ENV_VAR}` substitution in the config file, matching platform secrets managers that inject environment variables.
- The gateway MUST fail startup with a clear error when a referenced environment variable is missing.

#### Scenario: Provider key injected as env var
- **WHEN** a config references `${OPENAI_API_KEY}` and the platform injects it as an environment variable
- **THEN** the gateway authenticates to the provider using the injected key

#### Scenario: Missing env var fails startup
- **WHEN** a config references `${SOME_KEY}` and the environment variable is not set
- **THEN** the gateway fails to start with an error naming the missing variable

### Requirement: Lifecycle probes
- The gateway MUST expose `GET /health` returning 200 when the process is alive.
- The gateway MUST expose `GET /ready` returning 200 when configured providers are reachable and 503 otherwise.
- The gateway MUST shut down gracefully on SIGTERM, completing in-flight requests.
- SIGTERM MUST be the documented shutdown signal for platform integration (systemd `StopSignal`, ECS stop, Cloud Run shutdown).

#### Scenario: Health probe responds
- **WHEN** the gateway is running
- **THEN** `GET /health` returns 200

#### Scenario: Graceful shutdown on SIGTERM
- **WHEN** the gateway process receives SIGTERM
- **THEN** it completes in-flight requests and exits cleanly

### Requirement: Multi-instance semantics are documented
- The repository documentation MUST state that memory cache and in-memory rate limiters are per-process: scaled instances share no cache or limits unless a shared backend (Redis) is configured.

#### Scenario: Instance scaling documented
- **WHEN** an operator reviews deployment documentation for a scaled deployment
- **THEN** the docs state that each instance holds its own cache and rate-limit state, and shared cache/limiting requires a shared backend

### Requirement: Static instance deployment supported
- The repository MUST ship an install recipe for running the released binary on a Linux static instance: non-root user, systemd unit with restart-on-failure and SIGTERM stop, config path, and update procedure.
- The recipe MUST NOT require Docker or Kubernetes.

#### Scenario: Systemd-managed instance
- **WHEN** an operator follows the instance recipe on a Linux VM
- **THEN** the gateway runs as a non-root systemd service with restart-on-failure and a SIGTERM stop signal

### Requirement: Cloud container deployment supported
- The documentation MUST provide container platform patterns for AWS ECS/Fargate and GCP Cloud Run: image from a registry, container port from `PORT`/platform mapping, API keys from platform secrets managers injected as environment variables, and `/health` as the platform health check.
- The platform contract MUST be documented at the capability level so Azure Container Apps can be added as a follow-up target without changing these requirements.

#### Scenario: ECS task configured
- **WHEN** an operator follows the ECS pattern with Secrets Manager keys
- **THEN** the gateway starts in Fargate with keys injected as env vars and answers `/health` on the mapped port

#### Scenario: Cloud Run service configured
- **WHEN** an operator follows the Cloud Run pattern with a health check pointing at `/health`
- **THEN** the gateway starts in Cloud Run with keys injected as env vars, listens on the platform-provided `PORT`, and is marked healthy by the platform