# Request Routing

## Purpose
Select the provider that handles each chat request — by explicit provider, by model support with fallback, or by configured default — so requests reach a provider capable of serving them.

## Requirements

### Requirement: Router with provider registry
- The gateway MUST provide a `Router` holding a map of provider name to provider instance, plus `default_provider` and `fallback_providers` from configuration.
- `Router::new` MUST create providers from config and validate that default and fallback providers exist, returning a configuration error otherwise.
- The router MUST expose `get_provider`, `available_providers`, `available_models`, `available_models_with_providers`, and `is_model_supported`.

#### Scenario: Router created from valid config
- **WHEN** `Router::new` is called with a config whose default and fallback providers exist
- **THEN** the router is created with those providers registered

#### Scenario: Router rejects invalid default provider
- **WHEN** `Router::new` is called with a config whose default provider does not exist
- **THEN** it returns a configuration error

### Requirement: Model-based provider selection
- When a request does not specify a provider, the router MUST select the default provider if it supports the model.
- If the default provider does not support the model, the router MUST try fallback providers in order.
- If no provider supports the model, the router MUST return `GatewayError::ModelNotSupported`.

#### Scenario: Default provider supports the model
- **WHEN** a request names a model supported by the default provider and specifies no provider
- **THEN** the router routes to the default provider

#### Scenario: Fallback provider serves an unsupported default model
- **WHEN** the default provider does not support the requested model but a fallback provider does
- **THEN** the router routes to the fallback provider

#### Scenario: No provider supports the model
- **WHEN** no configured provider supports the requested model
- **THEN** the router returns `GatewayError::ModelNotSupported`

### Requirement: Explicit provider selection
- When a request specifies a provider, the router MUST route to that provider.
- Requesting a provider that does not exist MUST return `GatewayError::ProviderNotFound`.

#### Scenario: Explicit provider in request
- **WHEN** a request carries a `provider` field
- **THEN** the router routes to that named provider

#### Scenario: Unknown explicit provider
- **WHEN** a request specifies a provider name not in the registry
- **THEN** the router returns `GatewayError::ProviderNotFound`

### Requirement: Streaming routing
- The router MUST provide `route_stream` returning a boxed stream of `ChatChunk` results for streaming requests, mirroring `route` selection logic.

#### Scenario: Route streaming request
- **WHEN** a streaming request is routed
- **THEN** the router returns a stream of `ChatChunk` results from the selected provider
