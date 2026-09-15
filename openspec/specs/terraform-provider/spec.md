# Terraform Provider

## Purpose
Build a Go-based Terraform provider for infrastructure-as-code management of gateway configuration, enabling teams to declaratively define and version control their gateway setup across cloud providers.

## Requirements

### Requirement: Provider schema
- The Terraform provider MUST expose a schema with `endpoint` (required) and `api_key` (required, sensitive) fields.
- The provider MUST authenticate to the gateway API using the api_key.

#### Scenario: Provider initialization
- **WHEN** Terraform initializes the provider with endpoint and api_key
- **THEN** the provider connects to the gateway API

#### Scenario: Missing required fields
- **WHEN** endpoint or api_key is missing
- **THEN** Terraform returns a validation error

### Requirement: Gateway config resource
- The provider MUST expose `rust_ai_gateway_config` resource with: `host`, `port`, `workers`.
- The resource MUST support create, read, update, and delete operations.

#### Scenario: Create gateway config
- **WHEN** `rust_ai_gateway_config` is applied with valid values
- **THEN** the gateway configuration is updated

#### Scenario: Update gateway config
- **WHEN** `rust_ai_gateway_config` is modified
- **THEN** the gateway configuration is updated

#### Scenario: Delete gateway config
- **WHEN** `rust_ai_gateway_config` is removed from Terraform
- **THEN** the gateway configuration is reset to defaults

### Requirement: Provider resource
- The provider MUST expose `rust_ai_gateway_provider` resource with: `name`, `api_key` (sensitive), `base_url`, `models`.
- The resource MUST support CRUD operations.

#### Scenario: Add provider via Terraform
- **WHEN** `rust_ai_gateway_provider` is applied with valid configuration
- **THEN** the provider is added to the gateway

#### Scenario: Update provider models
- **WHEN** the `models` list is modified
- **THEN** the provider's model list is updated

### Requirement: Routing resource
- The provider MUST expose `rust_ai_gateway_routing` resource with: `default_provider`, `fallback` (list).
- The resource MUST validate that referenced providers exist.

#### Scenario: Configure routing
- **WHEN** `rust_ai_gateway_routing` is applied with valid providers
- **THEN** routing rules are updated

#### Scenario: Invalid provider reference
- **WHEN** routing references a non-existent provider
- **THEN** Terraform returns a validation error

### Requirement: Rate limit resource
- The provider MUST expose `rust_ai_gateway_rate_limit` resource with: `provider_name`, `requests_per_minute`, `tokens_per_minute`.

#### Scenario: Configure rate limit
- **WHEN** `rust_ai_gateway_rate_limit` is applied
- **THEN** rate limiting is configured for the specified provider

### Requirement: Cache resource
- The provider MUST expose `rust_ai_gateway_cache` resource with: `enabled`, `backend`, `memory`/`redis` options.

#### Scenario: Configure cache
- **WHEN** `rust_ai_gateway_cache` is applied with backend "redis"
- **THEN** caching is configured with Redis backend

### Requirement: Telemetry resource
- The provider MUST expose `rust_ai_gateway_telemetry` resource with: `enabled`, `otlp_endpoint`, `storage_enabled`, `storage_provider`, `storage_bucket`.

#### Scenario: Configure telemetry
- **WHEN** `rust_ai_gateway_telemetry` is applied
- **THEN** telemetry is configured with OTLP and storage settings

### Requirement: Data sources
- The provider MUST expose `rust_ai_gateway_config` data source to read current configuration.

#### Scenario: Read current config
- **WHEN** `data "rust_ai_gateway_config" "current"` is referenced
- **THEN** it returns the current gateway configuration

### Requirement: AWS deployment module
- The provider MUST include an AWS module in `terraform/modules/aws/`.
- The module MUST deploy the gateway on EC2/ECS with VPC, subnets, security group, and load balancer.
- The module MUST output `endpoint` for use with resources.

#### Scenario: Deploy to AWS
- **WHEN** the AWS module is applied with vpc_id and subnet_ids
- **THEN** the gateway is deployed and accessible via the output endpoint

### Requirement: Azure deployment module
- The provider MUST include an Azure module in `terraform/modules/azure/`.
- The module MUST deploy the gateway on Azure Container Instances or AKS.

#### Scenario: Deploy to Azure
- **WHEN** the Azure module is applied
- **THEN** the gateway is deployed on Azure

### Requirement: GCP deployment module
- The provider MUST include a GCP module in `terraform/modules/gcp/`.
- The module MUST deploy the gateway on GCE or GKE.

#### Scenario: Deploy to GCP
- **WHEN** the GCP module is applied
- **THEN** the gateway is deployed on GCP

### Requirement: CLI integration
- The gateway CLI MUST provide `terraform export` command to export current config as Terraform HCL.
- The gateway CLI MUST provide `terraform import` command to import existing Terraform state.

#### Scenario: Export config to HCL
- **WHEN** `gateway-cli terraform export` is run
- **THEN** valid Terraform HCL is printed to stdout

#### Scenario: Import Terraform state
- **WHEN** `gateway-cli terraform import <state-file>` is run
- **THEN** the gateway config is updated from the Terraform state
