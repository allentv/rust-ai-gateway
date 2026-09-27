# Provider Abstraction

## Purpose
Unified interface for AI providers (OpenAI, Anthropic, Google, Azure OpenAI, Google Vertex AI, AWS Bedrock, custom) with a common request/response model and streaming support, so the rest of the gateway is provider-agnostic.

## Supported Providers

The gateway supports the following providers, categorized by tier. Providers are identified by their OpenRouter ID (e.g., `openai`, `anthropic`, `google`). Cloud providers are identified by their platform name (e.g., `azure`, `vertex`, `bedrock`). Unknown provider names in configuration are treated as custom OpenAI-compatible providers.

### Cloud Provider Integrations

The gateway provides first-class support for major cloud AI platforms via dedicated provider implementations. These go beyond OpenAI-compatible APIs, using native cloud SDKs and authentication mechanisms.

| Provider | Name | Authentication | Configuration Fields |
|----------|------|----------------|---------------------|
| Azure OpenAI | `azure` | API key + endpoint | `api_key`, `base_url`, `deployment`, `api_version` |
| Google Vertex AI | `vertex` | Service account / ADC | `project`, `location`, `api_key` (optional) |
| AWS Bedrock | `bedrock` | IAM credentials | `access_key`, `secret_key`, `region` |

Cloud provider implementations MUST support the full `Provider` trait including streaming, model validation, and error handling.

### Tier 1 — Major AI Labs (50+ models)

| Provider | OpenRouter ID | Model Count | Key Models |
|----------|---------------|-------------|------------|
| OpenAI | `openai` | 91 | gpt-5.x, gpt-4o, gpt-4.1, o3, o4-mini, gpt-3.5-turbo |
| Alibaba Qwen | `qwen` | 54 | qwen3.8, qwen3.7, qwen3.5, qwen3-coder, qwen-2.5 |
| Google | `google` | 41 | gemini-3.x, gemini-2.5, gemma-4, gemma-3 |
| Anthropic | `anthropic` | 27 | claude-sonnet-5, claude-opus-5, claude-fable-5, claude-haiku-4.5 |
| Mistral AI | `mistralai` | 24 | mistral-medium-3.5, mistral-large, codestral, ministral |

### Tier 2 — Significant Providers (5-20 models)

| Provider | OpenRouter ID | Model Count | Key Models |
|----------|---------------|-------------|------------|
| Zhipu AI | `z-ai` | 19 | glm-5.3, glm-5.2, glm-4.7, glm-4.5 |
| DeepSeek | `deepseek` | 18 | deepseek-v4, deepseek-v3.2, deepseek-r1 |
| NVIDIA | `nvidia` | 10 | nemotron-3.5, nemotron-3-ultra, nemotron-3-super |
| MiniMax | `minimax` | 9 | minimax-m3, minimax-m2.7, minimax-m2.5 |
| Meta-Llama | `meta-llama` | 8 | llama-4-maverick, llama-4-scout, llama-3.3-70b |
| Moonshot AI | `moonshotai` | 8 | kimi-k3, kimi-k2.7, kimi-k2.5 |
| Meta | `meta` | 7 | muse-spark-1.3, muse-glimmer-30b |
| Tencent | `tencent` | 7 | hy4-preview, hy3, hunyuan-a13b |
| X-AI | `x-ai` | 7 | grok-4.6, grok-4.5, grok-4.3 |
| ByteDance Seed | `bytedance-seed` | 6 | seed-2-1-turbo, seed-2.0-code |
| InclusionAI | `inclusionai` | 6 | ling-3.0-flash, ling-3.0-flash-fin |
| Amazon | `amazon` | 5 | nova-premier-v1, nova-pro-v1, nova-lite-v1 |
| Cohere | `cohere` | 5 | command-a, command-r-plus |
| Perplexity | `perplexity` | 5 | sonar-pro, sonar-reasoning-pro |
| Thinking Machines | `thinkingmachines` | 5 | inkling, inkling-small |

### Tier 3 — Specialized/Smaller Providers (1-4 models)

| Provider | OpenRouter ID | Model Count | Key Models |
|----------|---------------|-------------|------------|
| Aion Labs | `aion-labs` | 4 | aion-3.0, aion-3.0-mini |
| Poolside | `poolside` | 4 | laguna-s-2.1, laguna-xs-2.1 |
| Sakana | `sakana` | 4 | fugu-ultra-v2, fugu-max |
| Nous Research | `nousresearch` | 3 | hermes-4-405b, hermes-3-70b |
| SAO10K | `sao10k` | 3 | l3.3-euryale-70b |
| TheDrummer | `thedrummer` | 3 | cydonia-24b, skyfall-36b |
| IBM Granite | `ibm-granite` | 2 | granite-4.2-8b, granite-4.0-h-micro |
| Inception | `inception` | 2 | mercury-2.5, mercury-2 |
| KwaiPilot | `kwaipilot` | 2 | kat-coder-pro-v2.5 |
| Microsoft | `microsoft` | 2 | phi-4, wizardlm-2-8x22b |
| Morph | `morph` | 2 | morph-v3-large, morph-v3-fast |
| Reka AI | `rekaai` | 2 | reka-flash-3, reka-edge |
| Relace | `relace` | 2 | relace-apply-3, relace-search |
| StepFun | `stepfun` | 2 | step-3.7-flash, step-3.5-flash |
| Upstage | `upstage` | 2 | solar-pro4, solar-pro-3 |
| Xiaomi | `xiaomi` | 2 | mimo-v2.5-pro, mimo-v2.5 |
| Fireworks AI | `fireworks` | — | Llama, Mixtral (OpenAI-compatible) |
| OpenRouter | `openrouter` | — | Meta-provider (400+ models) |
| Writer | `writer` | 1 | palmyra-x5 |
| Others | various | 1 each | Baidu ERNIE, Arcee Trinity, Liquid LFM, etc. |

### OpenRouter Virtual Aliases

The gateway supports OpenRouter's virtual aliases (prefixed with `~`) for always-latest model resolution:

| Alias | Resolves To |
|-------|-------------|
| `~openai/gpt-latest` | Latest GPT model |
| `~anthropic/claude-sonnet-latest` | Latest Claude Sonnet |
| `~anthropic/claude-opus-latest` | Latest Claude Opus |
| `~anthropic/claude-haiku-latest` | Latest Claude Haiku |
| `~google/gemini-pro-latest` | Latest Gemini Pro |
| `~google/gemini-flash-latest` | Latest Gemini Flash |
| `~deepseek/deepseek-pro-latest` | Latest DeepSeek Pro |
| `~deepseek/deepseek-flash-latest` | Latest DeepSeek Flash |
| `~x-ai/grok-latest` | Latest Grok |
| `~z-ai/glm-latest` | Latest GLM |

## Requirements

### Requirement: Unified Provider trait
- The gateway MUST expose a `Provider` trait with `complete_chat`, `stream_chat`, `name`, `supports_streaming`, `supported_models`, and `supports_model` methods.
- Implementations MUST be `Send + Sync`.
- The trait MUST be async via `async_trait` and return `GatewayError` for failures.

#### Scenario: Provider trait is implemented
- **WHEN** a provider crate implements the `Provider` trait
- **THEN** it provides complete_chat, stream_chat, name, supports_streaming, supported_models, and supports_model

### Requirement: OpenAI provider with streaming
- The gateway MUST ship an OpenAI provider supporting at minimum gpt-5.x, gpt-4o, gpt-4.1, o3, o4-mini, gpt-3.5-turbo.
- It MUST support SSE streaming via `reqwest` `bytes_stream()`.
- It MUST reject unsupported models with `GatewayError::ModelNotSupported`.
- It MUST convert internal `Message` types to OpenAI API format.
- It MUST support batch variants (model names with `:batch` suffix) when the upstream API supports them.

#### Scenario: OpenAI complete chat
- **WHEN** a request for a supported OpenAI model is made
- **THEN** the provider returns a `ChatResponse` with content, usage, and model

#### Scenario: OpenAI streaming
- **WHEN** `stream: true` is set for a supported OpenAI model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from SSE

#### Scenario: OpenAI unsupported model
- **WHEN** a request is made for a model not in the supported list
- **THEN** the provider returns `GatewayError::ModelNotSupported`

#### Scenario: OpenAI batch variants
- **WHEN** a request is made for a model with `:batch` suffix (e.g., `gpt-4o:batch`)
- **THEN** the provider strips the suffix and routes to the base model with batch parameters

### Requirement: Anthropic provider with streaming
- The gateway MUST ship an Anthropic provider supporting the claude model family (claude-sonnet-5, claude-opus-5, claude-fable-5, claude-haiku-4.5, claude-sonnet-4.5, claude-opus-4, claude-3-haiku).
- It MUST handle system message extraction from `ChatRequest`.
- It MUST support SSE streaming with Anthropic event types (`content_block_delta`, `message_stop`, etc.).
- It MUST reject unsupported models with `GatewayError::ModelNotSupported`.
- It MUST support batch variants (model names with `:batch` suffix).

#### Scenario: Anthropic system message extraction
- **WHEN** a `ChatRequest` contains a system role message
- **THEN** the provider extracts it into the Anthropic system field and sends remaining messages as the message list

#### Scenario: Anthropic streaming
- **WHEN** `stream: true` is set for a supported Anthropic model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from Anthropic SSE event types

#### Scenario: Anthropic batch variants
- **WHEN** a request is made for a model with `:batch` suffix
- **THEN** the provider strips the suffix and routes to the base model with batch parameters

### Requirement: Google provider
- The gateway MUST ship a Google provider implementing the `Provider` trait.
- It MUST support the gemini family (gemini-3.x, gemini-2.5, gemma-4, gemma-3).
- Stub status: API calls return `GatewayError::Internal` until real implementation lands.

#### Scenario: Google provider stub behavior
- **WHEN** an API call is attempted on the Google provider
- **THEN** it returns `GatewayError::Internal` with a placeholder error

### Requirement: Azure OpenAI provider
- The gateway MUST ship an Azure OpenAI provider implementing the `Provider` trait.
- It MUST authenticate using an API key and endpoint URL.
- It MUST support deployment-based model routing (each deployment maps to a model).
- It MUST support configurable API versions via `api_version` field.
- It MUST support the Azure OpenAI API format for chat completions and streaming.
- It MUST support both standard and on-your-data extensions where applicable.

#### Scenario: Azure OpenAI complete chat
- **WHEN** a request for a supported Azure model is made
- **THEN** the provider routes to the appropriate deployment and returns a `ChatResponse`

#### Scenario: Azure OpenAI streaming
- **WHEN** `stream: true` is set for a supported Azure model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from SSE

#### Scenario: Azure OpenAI deployment configuration
- **WHEN** a provider is configured with a `deployment` field
- **THEN** the provider uses that deployment for all model requests

#### Scenario: Azure OpenAI API version
- **WHEN** a provider is configured with an `api_version` field
- **THEN** the provider uses that API version in requests

### Requirement: Google Vertex AI provider
- The gateway MUST ship a Google Vertex AI provider implementing the `Provider` trait.
- It MUST authenticate using Application Default Credentials (ADC) or explicit API key.
- It MUST support project-based routing with configurable project and location.
- It MUST support the Vertex AI API format for chat completions and streaming.
- It MUST support both text and multimodal models where applicable.

#### Scenario: Vertex AI complete chat
- **WHEN** a request for a supported Vertex model is made
- **THEN** the provider routes to the appropriate project/location and returns a `ChatResponse`

#### Scenario: Vertex AI streaming
- **WHEN** `stream: true` is set for a supported Vertex model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from SSE

#### Scenario: Vertex AI project configuration
- **WHEN** a provider is configured with `project` and `location` fields
- **THEN** the provider uses those values for API endpoint construction

### Requirement: AWS Bedrock provider
- The gateway MUST ship an AWS Bedrock provider implementing the `Provider` trait.
- It MUST authenticate using IAM credentials (access key + secret key) or AWS profiles.
- It MUST support region-based routing with configurable region.
- It MUST support the Bedrock API format for model invocations.
- It MUST support model ARN or model ID based routing.
- It MUST support both streaming and non-streaming invocations.

#### Scenario: Bedrock complete chat
- **WHEN** a request for a supported Bedrock model is made
- **THEN** the provider invokes the model via Bedrock API and returns a `ChatResponse`

#### Scenario: Bedrock streaming
- **WHEN** `stream: true` is set for a supported Bedrock model
- **THEN** the provider returns a stream of `ChatChunk` events parsed from SSE

#### Scenario: Bedrock region configuration
- **WHEN** a provider is configured with a `region` field
- **THEN** the provider uses that region for API requests

### Requirement: Custom OpenAI-compatible provider
- The gateway MUST support custom OpenAI-compatible providers with a configurable model list.
- Unknown provider names in configuration MUST be treated as custom OpenAI-compatible providers.
- This enables support for all Tier 2 and Tier 3 providers without dedicated implementations.

#### Scenario: Custom provider with configured models
- **WHEN** a custom provider is configured with a model list
- **THEN** the provider serves those models through the OpenAI-compatible API format

#### Scenario: Tier 2/3 provider via custom configuration
- **WHEN** a user configures a Tier 2/3 provider (e.g., `deepseek`, `mistralai`, `qwen`) with a base URL and API key
- **THEN** the gateway routes requests using the OpenAI-compatible format

### Requirement: Provider configuration via YAML
- The gateway MUST support provider configuration via YAML config file.
- Each provider entry MUST include `api_key` and `base_url`.
- Each provider entry SHOULD include a `models` list for custom providers.
- Unknown provider names MUST be treated as custom OpenAI-compatible providers.
- Cloud provider entries MUST include their specific configuration fields (see Cloud Provider Integrations section).
- The provider configuration schema MUST support the following optional fields for cloud providers:
  - `deployment`: Option<String> — Azure OpenAI deployment name
  - `api_version`: Option<String> — Azure OpenAI API version
  - `project`: Option<String> — Google Vertex AI project ID
  - `location`: Option<String> — Google Vertex AI location
  - `access_key`: Option<String> — AWS Bedrock access key
  - `secret_key`: Option<String> — AWS Bedrock secret key
  - `region`: Option<String> — AWS Bedrock region

#### Example: Provider configuration
```yaml
providers:
  # Built-in providers (use native API format)
  openai:
    api_key: $OPENAI_API_KEY
    base_url: https://api.openai.com/v1
  anthropic:
    api_key: $ANTHROPIC_API_KEY
    base_url: https://api.anthropic.com/v1
  google:
    api_key: $GOOGLE_API_KEY
    base_url: https://generativelanguage.googleapis.com/v1beta

  # Cloud provider integrations (native cloud APIs)
  azure:
    api_key: $AZURE_OPENAI_API_KEY
    base_url: https://your-resource.openai.azure.com
    deployment: gpt-4o
    api_version: "2024-02-01"
  vertex:
    project: your-gcp-project-id
    location: us-central1
    # api_key: (optional, uses ADC by default)
  bedrock:
    access_key: $AWS_ACCESS_KEY_ID
    secret_key: $AWS_SECRET_ACCESS_KEY
    region: us-east-1

  # Custom OpenAI-compatible providers (Tier 2/3)
  deepseek:
    api_key: $DEEPSEEK_API_KEY
    base_url: https://api.deepseek.com/v1
    models: [deepseek-v4-pro, deepseek-v4-flash, deepseek-v3.2, deepseek-r1]

  mistralai:
    api_key: $MISTRAL_API_KEY
    base_url: https://api.mistral.ai/v1
    models: [mistral-medium-3.5, mistral-large, codestral-2508, ministral-8b]

  qwen:
    api_key: $DASHSCOPE_API_KEY
    base_url: https://dashscope.aliyuncs.com/compatible-mode/v1
    models: [qwen3.8-max, qwen3.5-plus, qwen3-coder, qwen3-235b-a22b]

  x-ai:
    api_key: $XAI_API_KEY
    base_url: https://api.x.ai/v1
    models: [grok-4.6, grok-4.5, grok-4.3]

  meta-llama:
    api_key: $TOGETHER_API_KEY
    base_url: https://api.together.xyz/v1
    models: [llama-4-maverick, llama-4-scout, llama-3.3-70b-instruct]

  nvidia:
    api_key: $NVIDIA_API_KEY
    base_url: https://integrate.api.nvidia.com/v1
    models: [nemotron-3.5-lightning, nemotron-3-super-120b]

  perplexity:
    api_key: $PERPLEXITY_API_KEY
    base_url: https://api.perplexity.ai
    models: [sonar-pro, sonar-reasoning-pro, sonar-deep-research]

  # Fireworks AI (OpenAI-compatible, fast inference)
  fireworks:
    api_key: $FIREWORKS_API_KEY
    base_url: https://api.fireworks.ai/inference/v1
    models: [accounts/fireworks/models/llama-v3p1-70b-instruct, accounts/fireworks/models/mixtral-8x7b-instruct]

  # OpenRouter as a meta-provider (access 400+ models via single key)
  openrouter:
    api_key: $OPENROUTER_API_KEY
    base_url: https://openrouter.ai/api/v1
    models: [openai/gpt-4o, anthropic/claude-sonnet-4, google/gemini-2.5-pro, deepseek/deepseek-v4-pro]
```

#### Scenario: Configure built-in provider
- **WHEN** a user configures `openai`, `anthropic`, `google`, `azure`, `vertex`, or `bedrock` in the providers section
- **THEN** the gateway uses the native provider implementation

#### Scenario: Configure cloud provider
- **WHEN** a user configures `azure`, `vertex`, or `bedrock` in the providers section
- **THEN** the gateway uses the dedicated cloud provider implementation with the appropriate authentication and configuration

#### Scenario: Configure custom provider
- **WHEN** a user configures an unknown provider name (e.g., `deepseek`, `mistralai`)
- **THEN** the gateway creates a CustomProvider using OpenAI-compatible API format

#### Scenario: Configure OpenRouter as meta-provider
- **WHEN** a user configures `openrouter` with an OpenRouter API key
- **THEN** the gateway can access any OpenRouter model by its full ID (e.g., `openai/gpt-4o`)

### Requirement: Provider isolation
- Each provider implementation MUST be self-contained and MUST NOT depend on other providers.
- Providers MUST be created via a factory in the router based on provider name (openai, anthropic, google, azure, vertex, bedrock, or custom).

#### Scenario: Provider factory dispatch
- **WHEN** the router creates a provider by name
- **THEN** it instantiates the matching provider implementation (openai, anthropic, google, azure, vertex, bedrock, or custom)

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
