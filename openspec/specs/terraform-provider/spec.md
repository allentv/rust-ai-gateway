# Terraform Provider

## Purpose
Build a Go-based Terraform provider for infrastructure-as-code management of gateway configuration, enabling teams to declaratively define and version control their gateway setup across cloud providers.

## Implementation Status

> **Last reconciled: 2026-09-20** with code in `terraform/provider/`.
>
> The provider uses a **file-based** model: it reads/writes the gateway YAML config file (`gateway.yaml`). It does NOT connect to a live API endpoint.

### Implemented (6 resources, 1 data source)

| Terraform Name | Code File | Status |
|---|---|---|
| `tributary_config` | `resource_config.go` | ✅ Implemented |
| `tributary_provider` | `resource_provider.go` | ✅ Implemented |
| `tributary_routing` | `resource_routing.go` | ✅ Implemented |
| `tributary_cache` | `resource_cache.go` | ✅ Implemented |
| `tributary_rate_limit` | `resource_rate_limit.go` | ✅ Implemented |
| `tributary_telemetry` | `resource_telemetry.go` | ✅ Implemented |
| `data.tributary_config` | `data_source_config.go` | ✅ Implemented |

### Not Implemented

- Governance policy, routing rule, PII detection, and data retention resources (see [Deferred](#deferred) section below)
- Cloud deployment modules (AWS, Azure, GCP)
- CLI integration (`terraform export` / `terraform import`)

---

## Requirements

### Requirement: Provider schema
- The Terraform provider MUST expose a schema with a `config_path` field (required, defaults to env `TRIBUTARY_CONFIG` or `gateway.yaml`).
- The provider MUST load the gateway YAML configuration from `config_path` on initialization.

#### Scenario: Provider initialization
- **WHEN** Terraform initializes the provider with config_path
- **THEN** the provider loads the gateway YAML config from disk

#### Scenario: Missing config file
- **WHEN** the file at config_path does not exist or is invalid YAML
- **THEN** Terraform returns a validation error

### Requirement: Gateway config resource
- The provider MUST expose `tributary_config` resource with: `host`, `port`, `workers`.
- The resource MUST support create, read, update, and delete operations.

#### Scenario: Create gateway config
- **WHEN** `tributary_config` is applied with valid values
- **THEN** the gateway configuration is updated

#### Scenario: Update gateway config
- **WHEN** `tributary_config` is modified
- **THEN** the gateway configuration is updated

#### Scenario: Delete gateway config
- **WHEN** `tributary_config` is removed from Terraform
- **THEN** the gateway configuration is reset to defaults

### Requirement: Provider resource
- The provider MUST expose `tributary_provider` resource with: `name`, `api_key` (sensitive), `base_url`, `models`.
- The resource MUST support CRUD operations.

#### Scenario: Add provider via Terraform
- **WHEN** `tributary_provider` is applied with valid configuration
- **THEN** the provider is added to the gateway

#### Scenario: Update provider models
- **WHEN** the `models` list is modified
- **THEN** the provider's model list is updated

### Requirement: Routing resource
- The provider MUST expose `tributary_routing` resource with: `default_provider` (required), `fallback_providers` (optional list).
- The resource MUST support create, read, update, and delete operations.

#### Scenario: Configure routing
- **WHEN** `tributary_routing` is applied with valid providers
- **THEN** routing rules are updated

#### Scenario: Delete routing
- **WHEN** `tributary_routing` is removed from Terraform
- **THEN** routing is reset to defaults (default_provider: "openai", no fallbacks)

### Requirement: Rate limit resource
- The provider MUST expose `tributary_rate_limit` resource with: `provider_name` (required, force-new), `requests_per_minute`, `tokens_per_minute`.
- The resource MUST support create, read, update, and delete operations.

#### Scenario: Configure rate limit
- **WHEN** `tributary_rate_limit` is applied
- **THEN** rate limiting is configured for the specified provider

### Requirement: Cache resource
- The provider MUST expose `tributary_cache` resource with: `enabled`, `backend` (memory/redis), `ttl_seconds`, `max_size`, `pool_size`, `redis_url`.
- The resource MUST support create, read, update, and delete operations.

#### Scenario: Configure cache
- **WHEN** `tributary_cache` is applied with backend "redis"
- **THEN** caching is configured with Redis backend

### Requirement: Telemetry resource
- The provider MUST expose `tributary_telemetry` resource with: `enabled`, `service_name`.
- The resource MUST support create, read, update, and delete operations.

#### Scenario: Configure telemetry
- **WHEN** `tributary_telemetry` is applied
- **THEN** telemetry is configured with the specified service name

### Requirement: Data sources
- The provider MUST expose `tributary_config` data source to read current configuration.
- The data source MUST return: `host`, `port`, `workers`, `default_provider`, `fallback_providers`, `cache_enabled`, `cache_backend`, `providers` (map).

#### Scenario: Read current config
- **WHEN** `data "tributary_config" "current"` is referenced
- **THEN** it returns the current gateway configuration

---

## Deferred

The following requirements are **not implemented** in the current provider. They represent future work or features that depend on gateway capabilities not yet built.

### Governance policy resource
- **Terraform name:** `tributary_governance_policy`
- **Schema:** `name`, `enabled`, `priority`, `description`, `rules` (list of rule objects), `action` (allow/deny/log/transform), `response`.
- **Depends on:** Governance engine in the core gateway.
- **Status:** Not implemented.

### Routing rule resource
- **Terraform name:** `tributary_routing_rule`
- **Schema:** `name`, `priority`, `enabled`, `match` (team, key_metadata, request_body_contains, etc.), `action` (allocate, cost_aware, compliance_route, etc.).
- **Depends on:** Advanced routing engine in the core gateway.
- **Status:** Not implemented.

### PII detection resource
- **Terraform name:** `tributary_pii_detection`
- **Schema:** `enabled`, `categories` (list), `default_action`, `scope`, `exclusions`.
- **Depends on:** PII detection subsystem in the core gateway.
- **Status:** Not implemented.

### Data retention resource
- **Terraform name:** `tributary_data_retention`
- **Schema:** `request_content_retention_days`, `audit_logs_retention_days`, `governance_logs_retention_days`, `pii_events_retention_days`, `telemetry_retention_days`, `usage_data_retention_days`.
- **Depends on:** Data retention subsystem in the core gateway.
- **Status:** Not implemented.

### AWS deployment module
- **Path:** `terraform/modules/aws/`
- **Scope:** Deploy the gateway on EC2/ECS with VPC, subnets, security group, and load balancer.
- **Status:** Not implemented. No `terraform/modules/` directory exists.

### Azure deployment module
- **Path:** `terraform/modules/azure/`
- **Scope:** Deploy the gateway on Azure Container Instances or AKS.
- **Status:** Not implemented.

### GCP deployment module
- **Path:** `terraform/modules/gcp/`
- **Scope:** Deploy the gateway on GCE or GKE.
- **Status:** Not implemented.

### CLI integration
- **Scope:** `gateway-cli terraform export` to export current config as Terraform HCL; `gateway-cli terraform import` to import existing Terraform state.
- **Depends on:** CLI tool with terraform subcommands.
- **Status:** Not implemented.
