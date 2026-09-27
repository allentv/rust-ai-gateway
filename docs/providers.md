# Providers

Providers are the gateway's abstraction over upstream AI APIs. Each provider implements a unified `Provider` trait, letting the gateway route requests and streaming responses across backends with a single OpenAI-compatible surface. The trait and implementations live in `crates/gateway-core/src/providers/`; behavior is governed by the [provider-abstraction spec](../openspec/specs/provider-abstraction/spec.md).

## The `Provider` trait

Defined in `crates/gateway-core/src/providers/traits.rs`:

```rust
#[async_trait]
pub trait Provider: Send + Sync {
    async fn complete_chat(&self, request: ChatRequest) -> Result<ChatResponse, GatewayError>;
    async fn stream_chat(
        &self,
        request: ChatRequest,
    ) -> Result<BoxStream<'static, Result<ChatChunk, GatewayError>>, GatewayError>;

    fn base_url(&self) -> &str;
    fn name(&self) -> &str;

    fn supports_streaming(&self) -> bool { true }

    fn supported_models(&self) -> Vec<&str>;
    fn supports_model(&self, model: &str) -> bool {
        self.supported_models().iter().any(|m| m == &model)
    }
}
```

Key points:

- **Two call shapes**: `complete_chat` returns a full `ChatResponse`; `stream_chat` returns an async stream of `ChatChunk`s.
- **Model support**: `supported_models()` advertises the models available through this provider; the router uses `supports_model()` for model-based selection and `/v1/models` aggregation.
- **Streaming** is on by default via the default `supports_streaming()` implementation.
- Errors are returned as `GatewayError`, which the API layer maps to HTTP status codes (see [api-reference.md](api-reference.md#error-mapping)).

A provider is wired in by:

1. Adding a file in `crates/gateway-core/src/providers/` implementing the trait,
2. Re-exporting it from `providers/mod.rs`,
3. Adding its `ProviderConfig` entry to the config schema, and
4. Constructing it from config when the router is built.

## Built-in providers

The gateway includes six built-in providers: OpenAI, Anthropic, Azure OpenAI, Google Vertex AI, AWS Bedrock, and Google (stub). Each implements the `Provider` trait and can be configured under the `providers` map.

### OpenAI

- **Source**: `crates/gateway-core/src/providers/openai/mod.rs`
- **Name**: `openai`
- **Default models**: `gpt-4o`, `gpt-4o-mini`, `gpt-4-turbo`, `gpt-4`, `gpt-3.5-turbo`
- **Streaming**: full SSE streaming passthrough (`complete_chat` and `stream_chat`).
- **Request/response**: uses the OpenAI chat-completions wire format (`OpenAiRequest`/`OpenAiResponse`), including `role`/`content`/optional `name` messages, optional `max_tokens`/`temperature`, and `stream`.
- **Timeout**: 30 seconds default (`DEFAULT_TIMEOUT`).

Example config:

```yaml
providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4o
      - gpt-4o-mini
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
```

### Anthropic

- **Source**: `crates/gateway-core/src/providers/anthropic/mod.rs`
- **Name**: `anthropic`
- **Default models**: `claude-sonnet-4-20250514`, `claude-3-5-sonnet-20241022`, `claude-3-5-haiku-20241022`, `claude-3-opus-20240229`, `claude-3-sonnet-20240229`, `claude-3-haiku-20240307`
- **System message extraction**: the gateway separates `Role::System` messages into a distinct `system` field on the Anthropic request (Anthropic's API takes system prompts separately from the message list). User, assistant, and tool messages are mapped to roles in the message list.
- **Streaming event types** (Anthropic SSE, tagged by `type`): `content_block_delta` (carries incremental `delta.text`), `content_block_start`, `message_start`, and `message_stop`.
- **Timeout**: 30 seconds default.

Example config:

```yaml
providers:
  anthropic:
    api_key: "${ANTHROPIC_API_KEY}"
    base_url: "https://api.anthropic.com"
    models:
      - claude-sonnet-4-20250514
      - claude-3-5-sonnet-20241022
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
```

### Azure OpenAI

- **Source**: `crates/gateway-core/src/providers/azure/mod.rs`
- **Name**: `azure`
- **Default models**: `gpt-4o`, `gpt-4o-mini`, `gpt-4-turbo`, `gpt-4`, `gpt-3.5-turbo`
- **Streaming**: full SSE streaming passthrough (`complete_chat` and `stream_chat`).
- **Request/response**: uses the same OpenAI chat-completions wire format, but with Azure-specific endpoint structure. Authentication uses an API key (or Azure AD token). The endpoint is: `https://{resource}.openai.azure.com/openai/deployments/{deployment}/chat/completions?api-version={version}`
- **Config fields**:
  - `deployment`: the Azure deployment name (required)
  - `api_version`: the API version string (e.g. `2024-02-01`) (required)
  - `base_url`: the Azure OpenAI resource endpoint (e.g. `https://myresource.openai.azure.com`)
  - `api_key`: the Azure OpenAI API key
- **Timeout**: 30 seconds default.

Example config:

```yaml
providers:
  azure:
    api_key: "${AZURE_OPENAI_API_KEY}"
    base_url: "https://myresource.openai.azure.com"
    deployment: "gpt-4o-deployment"
    api_version: "2024-02-01"
    models:
      - gpt-4o
      - gpt-4o-mini
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
```

### Google Vertex AI

- **Source**: `crates/gateway-core/src/providers/vertex/mod.rs`
- **Name**: `vertex`
- **Default models**: `gemini-2.0-flash`, `gemini-2.0-pro`, `gemini-1.5-flash`, `gemini-1.5-pro`
- **Streaming**: full SSE streaming passthrough (`complete_chat` and `stream_chat`).
- **Request/response**: uses the Vertex AI `generateContent` wire format (different from OpenAI). Authentication uses an API key or service account. The endpoint is: `https://{location}-aiplatform.googleapis.com/v1/projects/{project}/locations/{location}/publishers/google/models/{model}:generateContent`
- **Config fields**:
  - `project`: the GCP project ID (required)
  - `location`: the GCP region (e.g. `us-central1`) (required)
  - `api_key`: the GCP API key (for simple use cases)
  - `base_url`: the Vertex AI endpoint (e.g. `https://us-central1-aiplatform.googleapis.com`)
- **Timeout**: 30 seconds default.

Example config:

```yaml
providers:
  vertex:
    api_key: "${GOOGLE_API_KEY}"
    base_url: "https://us-central1-aiplatform.googleapis.com"
    project: "my-gcp-project"
    location: "us-central1"
    models:
      - gemini-2.0-flash
      - gemini-2.0-pro
      - gemini-1.5-flash
      - gemini-1.5-pro
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
```

### AWS Bedrock

- **Source**: `crates/gateway-core/src/providers/bedrock/mod.rs`
- **Name**: `bedrock`
- **Default models**: `anthropic.claude-3-5-sonnet-20241022-v2:0`, `anthropic.claude-3-5-haiku-20241022-v2:0`, `anthropic.claude-3-opus-20240229-v1:0`, `anthropic.claude-3-sonnet-20240229-v1:0`, `anthropic.claude-3-haiku-20240307-v1:0`, `amazon.titan-text-express-v1`, `amazon.titan-text-lite-v1`, `meta.llama3-70b-instruct-v1:0`, `meta.llama3-8b-instruct-v1:0`, `meta.llama3.1-70b-instruct-v1:0`, `meta.llama3.1-8b-instruct-v1:0`, `mistral.mistral-7b-instruct-v0:2`, `mistral.mistral-large-2402-v1:0`, `mistral.mixtral-8x7b-instruct-v0:1`
- **Streaming**: full SSE streaming passthrough (`complete_chat` and `stream_chat`).
- **Request/response**: uses the Bedrock Converse API wire format (different from OpenAI). Authentication uses AWS SigV4 (HMAC-SHA256). The endpoint is: `https://bedrock-runtime.{region}.amazonaws.com/model/{model}/converse`
- **Config fields**:
  - `access_key`: the AWS access key ID (required)
  - `secret_key`: the AWS secret access key (required)
  - `region`: the AWS region (e.g. `us-east-1`) (required)
  - `base_url`: the Bedrock endpoint (optional, defaults to `https://bedrock-runtime.{region}.amazonaws.com`)
- **Supported model families**: Anthropic Claude, Amazon Titan, Meta Llama, Mistral/Mixtral.
- **Timeout**: 30 seconds default.

Example config:

```yaml
providers:
  bedrock:
    access_key: "${AWS_ACCESS_KEY_ID}"
    secret_key: "${AWS_SECRET_ACCESS_KEY}"
    region: "us-east-1"
    models:
      - anthropic.claude-3-5-sonnet-20241022-v2:0
      - anthropic.claude-3-5-haiku-20241022-v2:0
      - meta.llama3-70b-instruct-v1:0
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
```

### Google (stub)

- **Source**: `crates/gateway-core/src/providers/google.rs`
- **Name**: `google`
- **Status**: **Stub — not yet implemented.** Both `complete_chat` and `stream_chat` return `GatewayError::Internal("Google provider not yet implemented")`. The declared models are `gemini-2.0-flash`, `gemini-2.0-pro`, `gemini-1.5-flash`, `gemini-1.5-pro`, and it advertises streaming support, but no real API calls are made.

Example config:

```yaml
providers:
  google:
    api_key: "${GOOGLE_API_KEY}"
    base_url: "https://generativelanguage.googleapis.com/v1beta"
    models:
      - gemini-2.0-flash
      - gemini-2.0-pro
      - gemini-1.5-flash
      - gemini-1.5-pro
```

### Custom (OpenAI-compatible, stub)

- **Source**: `crates/gateway-core/src/providers/custom.rs`
- **Name**: the user-provided provider name (e.g. `local-llama`).
- **Status**: **Stub — not yet implemented.** Both `complete_chat` and `stream_chat` return `GatewayError::Internal("Custom provider '<name>' not yet implemented")`.
- **Purpose**: supports any OpenAI-compatible backend (e.g. a local model server) with a **configurable model list**, unlike the fixed model lists of OpenAI/Anthropic. The `CustomProvider` is constructed with the config's `name`, `api_key`, `base_url`, and `models`.

Example config (a local Ollama-style server):

```yaml
providers:
  local-llama:
    api_key: "no-key"
    base_url: "http://localhost:11434/v1"
    models:
      - llama3
      - mistral
```

## Configuring providers

Providers are configured under the top-level `providers` map. The name given as the key is the provider's routing identifier (returned by `name()` and used by `routing.default_provider` / `fallback_providers`). Each provider type has its own specific config fields:

- **Azure OpenAI**: requires `deployment`, `api_version`, `base_url`, and `api_key`.
- **Google Vertex AI**: requires `project`, `location`, and `api_key` (or service account).
- **AWS Bedrock**: requires `access_key`, `secret_key`, and `region`.

See [configuration.md](configuration.md#providers) for the full `ProviderConfig` reference and validation rules.

## Routing across providers

The router (`crates/gateway-core/src/router/`) selects a provider based on the default provider, model-based selection, and configured fallbacks, so requests can be transparently routed to whichever provider supports the requested model. The router supports model-based selection across all providers, including the new AWS Bedrock, Google Vertex AI, and Azure OpenAI providers. See the [request-routing spec](../openspec/specs/request-routing/spec.md) for details.