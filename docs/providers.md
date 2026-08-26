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

Providers are configured under the top-level `providers` map. The name given as the key is the provider's routing identifier (returned by `name()` and used by `routing.default_provider` / `fallback_providers`). See [configuration.md](configuration.md#providers) for the full `ProviderConfig` reference and validation rules.

## Routing across providers

The router (`crates/gateway-core/src/router/`) selects a provider based on the default provider, model-based selection, and configured fallbacks, so requests can be transparently routed to whichever provider supports the requested model. See the [request-routing spec](../openspec/specs/request-routing/spec.md) for details.