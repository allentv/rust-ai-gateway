# Provider Abstraction

## Purpose
Unified interface for AI providers (OpenAI, Anthropic, Google, custom) with a common request/response model and streaming support, so the rest of the gateway is provider-agnostic.

## Requirements

### Requirement: Unified Provider trait
- The gateway MUST expose a `Provider` trait with `complete_chat`, `stream_chat`, `name`, `supports_streaming`, `supported_models`, and `supports_model` methods.
- Implementations MUST be `Send + Sync`.
- The trait MUST be async via `async_trait` and return `GatewayError` for failures.

#### Scenario: Provider trait is implemented
- **WHEN** a provider crate implements the `Provider` trait
- **THEN** it provides complete_chat, stream_chat, name, supports_streaming, supported_models, and supports_model

### Requirement: OpenAI provider with streaming
- The gateway MUST ship an OpenAI provider supporting at minimum gpt-4o, gpt-4o-mini, gpt-4-turbo, gpt-4, gpt-3.5-turbo.
- It MUST support SSE streaming via `reqwest` `bytes_stream()`.
- It MUST reject unsupported models with `GatewayError::ModelNotSupported`.
- It MUST convert internal `Message` types to OpenAI API format.

#### Scenario: OpenAI complete chat
- **WHEN** a request for a supported OpenAI model is made
- **THEN** the provider returns a `ChatResponse` with content, usage, and model

#### Scenario: OpenAI streaming
- **WHEN** `stream: true` is set for a supported OpenAI model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from SSE

#### Scenario: OpenAI unsupported model
- **WHEN** a request is made for a model not in the supported list
- **THEN** the provider returns `GatewayError::ModelNotSupported`

### Requirement: Anthropic provider with streaming
- The gateway MUST ship an Anthropic provider supporting the claude model family (claude-sonnet-4, claude-3-5-sonnet, claude-3-5-haiku, claude-3-opus, claude-3-sonnet, claude-3-haiku).
- It MUST handle system message extraction from `ChatRequest`.
- It MUST support SSE streaming with Anthropic event types (`content_block_delta`, `message_stop`, etc.).
- It MUST reject unsupported models with `GatewayError::ModelNotSupported`.

#### Scenario: Anthropic system message extraction
- **WHEN** a `ChatRequest` contains a system role message
- **THEN** the provider extracts it into the Anthropic system field and sends remaining messages as the message list

#### Scenario: Anthropic streaming
- **WHEN** `stream: true` is set for a supported Anthropic model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from Anthropic SSE event types

### Requirement: Google provider
- The gateway MUST ship a Google provider implementing the `Provider` trait.
- It MUST support a placeholder model list (gemini family).
- Stub status: API calls return `GatewayError::Internal` until real implementation lands.

#### Scenario: Google provider stub behavior
- **WHEN** an API call is attempted on the Google provider
- **THEN** it returns `GatewayError::Internal` with a placeholder error

### Requirement: Custom OpenAI-compatible provider
- The gateway MUST support custom OpenAI-compatible providers with a configurable model list.
- Unknown provider names in configuration MUST be treated as custom OpenAI-compatible providers.

#### Scenario: Custom provider with configured models
- **WHEN** a custom provider is configured with a model list
- **THEN** the provider serves those models through the OpenAI-compatible API format

### Requirement: Provider isolation
- Each provider implementation MUST be self-contained and MUST NOT depend on other providers.
- Providers MUST be created via a factory in the router based on provider name (openai, anthropic, google, or custom).

#### Scenario: Provider factory dispatch
- **WHEN** the router creates a provider by name
- **THEN** it instantiates the matching provider implementation (openai, anthropic, google, or custom)

### Requirement: Provider management API
- The gateway MUST provide API endpoints for managing providers:
  - `POST /v1/providers` — add a new provider
  - `GET /v1/providers` — list all providers
  - `GET /v1/providers/{name}` — get provider details
  - `PUT /v1/providers/{name}` — update provider
  - `DELETE /v1/providers/{name}` — remove provider
- Provider management MUST be protected by RBAC (admin role required).
- Provider configurations MUST be validated before applying.

#### Scenario: Add provider via API
- **WHEN** a request is made to `POST /v1/providers` with valid configuration
- **THEN** the gateway validates the configuration and adds the provider

#### Scenario: List providers via API
- **WHEN** a request is made to `GET /v1/providers`
- **THEN** the gateway returns the list of configured providers

#### Scenario: Update provider via API
- **WHEN** a request is made to `PUT /v1/providers/{name}` with valid configuration
- **THEN** the gateway validates the new configuration and updates the provider

#### Scenario: Remove provider via API
- **WHEN** a request is made to `DELETE /v1/providers/{name}`
- **THEN** the gateway removes the provider and updates routing rules

#### Scenario: Provider management access control
- **WHEN** a user without admin role requests provider management
- **THEN** the gateway returns `403 Forbidden`

### Requirement: Provider management with virtual keys
- The gateway MUST support virtual keys per provider.
- Virtual keys MUST be configured per provider with budget and rate limits.
- The gateway MUST track usage per virtual key per provider.

#### Scenario: Virtual key per provider
- **WHEN** a virtual key is configured for a provider
- **THEN** the gateway uses the virtual key for that provider

#### Scenario: Virtual key budget per provider
- **WHEN** a virtual key exceeds its budget for a provider
- **THEN** the gateway returns `429 Too Many Requests`

#### Scenario: Virtual key rate limit per provider
- **WHEN** a virtual key exceeds its rate limit for a provider
- **THEN** the gateway returns `429 Too Many Requests` with `Retry-After` header
