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

### Requirement: Governance policy resource
- The provider MUST expose `rust_ai_gateway_governance_policy` resource with: `name`, `enabled`, `priority`, `description`, `rules` (list of rule objects), `action`, `response`.
- The resource MUST support CRUD operations.
- The `rules` field MUST accept the full rule schema (type-specific fields).
- The `action` field MUST accept: `allow`, `deny`, `log`, `transform`.

#### Scenario: Create governance policy via Terraform
- **WHEN** `rust_ai_gateway_governance_policy` is applied with valid configuration
- **THEN** the governance policy is created and active immediately

#### Scenario: Update governance policy
- **WHEN** the `rules` or `action` field is modified
- **THEN** the policy is updated and takes effect immediately

#### Scenario: Delete governance policy
- **WHEN** `rust_ai_gateway_governance_policy` is removed from Terraform
- **THEN** the policy is deleted from the gateway

### Requirement: Routing rule resource
- The provider MUST expose `rust_ai_gateway_routing_rule` resource with: `name`, `priority`, `enabled`, `match` (match conditions block), `action` (action block with type-specific fields).
- The resource MUST support CRUD operations.
- The `match` block MUST accept: `team`, `key_metadata`, `request_body_contains`, `system_prompt_contains`, `provider`, `model`, `time_of_day`, `cost_budget_remaining`, `pii_detected`, `request_size_tokens`, `latency_sla`, `region`.
- The `action.type` field MUST accept: `allocate`, `cost_aware`, `compliance_route`, `pii_route`, `latency_route`, `canary`, `ab_split`, `enrich`, `enforce_budget`, `output_guard`, `deprecate`.
- The resource MUST validate that the action type and its fields are consistent.

```hcl
resource "rust_ai_gateway_routing_rule" "coding_engineering" {
  name     = "coding-engineering"
  priority = 10
  enabled  = true

  match {
    team = ["engineering", "backend", "frontend"]

    or {
      key_metadata = {
        use_case = "coding"
      }
    }

    or {
      request_body_contains = ["```", "function ", "def "]
    }
  }

  action {
    type      = "allocate"
    model     = "claude-3-opus"
    provider  = "anthropic"
    max_tokens = 8192
  }
}

resource "rust_ai_gateway_routing_rule" "budget_downgrade" {
  name     = "budget-downgrade"
  priority = 15
  enabled  = true

  match {
    cost_budget_remaining {
      lt = 20
    }
  }

  action {
    type             = "cost_aware"
    fallback_model   = "gpt-3.5-turbo"
    fallback_provider = "openai"
    notify           = true
  }
}

resource "rust_ai_gateway_routing_rule" "hipaa_routing" {
  name     = "hipaa-routing"
  priority = 5
  enabled  = true

  match {
    key_metadata = {
      data_classification = "healthcare"
    }

    or {
      pii_detected = ["ssn", "medical_id"]
    }

    or {
      request_body_contains = ["patient", "diagnosis", "prescription"]
    }
  }

  action {
    type                         = "compliance_route"
    provider                     = "azure-openai"
    model                        = "gpt-4"
    compliance_certifications    = ["hipaa", "soc2"]
    data_residency               = "us"
  }
}
```

#### Scenario: Create routing rule via Terraform
- **WHEN** `rust_ai_gateway_routing_rule` is applied with valid configuration
- **THEN** the routing rule is created and active immediately

#### Scenario: Reorder routing rules
- **WHEN** multiple `rust_ai_gateway_routing_rule` resources are applied with different priorities
- **THEN** the gateway evaluates them in priority order

#### Scenario: Invalid routing rule
- **WHEN** `rust_ai_gateway_routing_rule` references a non-existent provider
- **THEN** Terraform returns a validation error

#### Scenario: Delete routing rule
- **WHEN** `rust_ai_gateway_routing_rule` is removed from Terraform
- **THEN** the routing rule is deleted from the gateway

### Requirement: PII detection resource
- The provider MUST expose `rust_ai_gateway_pii_detection` resource with: `enabled`, `categories` (list), `default_action`, `scope`, `exclusions`.
- The resource MUST support create, read, update, and delete operations.

```hcl
resource "rust_ai_gateway_pii_detection" "default" {
  enabled = true
  categories = ["email", "phone", "ssn", "credit_card", "ip_address"]
  default_action = "redact"
  scope          = "request_and_response"

  exclusions {
    type = "uuid"
  }
  exclusions {
    type = "api_key"
  }
}
```

#### Scenario: Configure PII detection via Terraform
- **WHEN** `rust_ai_gateway_pii_detection` is applied
- **THEN** PII detection is configured with the specified categories and actions

### Requirement: Data retention resource
- The provider MUST expose `rust_ai_gateway_data_retention` resource with: `request_content_retention_days`, `audit_logs_retention_days`, `governance_logs_retention_days`, `pii_events_retention_days`, `telemetry_retention_days`, `usage_data_retention_days`.
- The resource MUST support create, read, update, and delete operations.

```hcl
resource "rust_ai_gateway_data_retention" "default" {
  request_content_retention_days = 90
  audit_logs_retention_days      = 365
  governance_logs_retention_days = 365
  pii_events_retention_days      = 30
  telemetry_retention_days       = 90
  usage_data_retention_days      = 365
}
```

#### Scenario: Configure data retention via Terraform
- **WHEN** `rust_ai_gateway_data_retention` is applied
- **THEN** data retention policies are configured for all data categories

### Requirement: CLI integration
- The gateway CLI MUST provide `terraform export` command to export current config as Terraform HCL.
- The gateway CLI MUST provide `terraform import` command to import existing Terraform state.

#### Scenario: Export config to HCL
- **WHEN** `gateway-cli terraform export` is run
- **THEN** valid Terraform HCL is printed to stdout

#### Scenario: Import Terraform state
- **WHEN** `gateway-cli terraform import <state-file>` is run
- **THEN** the gateway config is updated from the Terraform state
