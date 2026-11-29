# API Reference

The Tributary Gateway exposes an OpenAI-compatible HTTP surface on the configured `server.host`/`server.port`. Endpoints, request/response shapes, and error mapping are defined in `crates/gateway-api/src/handlers/`. Behavior is governed by the [HTTP API spec](../openspec/specs/http-api/spec.md).

## Base URL

The server binds to `${server.host}:${server.port}` from the loaded configuration (default `0.0.0.0:8080`). All API routes are mounted at this address.

## Endpoints

| Method | Path | Description | Status |
|--------|------|-------------|--------|
| `GET`  | `/health` | Liveness probe; returns status JSON with no external dependencies | `200` |
| `POST` | `/v1/chat/completions` | Chat completions (OpenAI-compatible), non-streaming and SSE streaming | `200`, errors mapped per table below |
| `GET`  | `/v1/models` | List of available models across all providers | `200` |

> **Readiness probe (`GET /ready`)**: required by the [production-readiness spec](../openspec/specs/production-readiness/spec.md) to return `200 OK` when providers are reachable and `503 Service Unavailable` when unreachable. The endpoint is **not yet wired** into the axum router (see implementation status in [README.md](../README.md)); only `/health`, `/v1/chat/completions`, and `/v1/models` are currently registered.

## `GET /health`

Liveness check with no external dependencies. Always returns `200 OK`.

**Response body:**

```json
{
  "status": "ok",
  "service": "tributary-gateway",
  "version": "0.1.0"
}
```

- `service` is the literal string `tributary-gateway`.
- `version` is the crate package version (`CARGO_PKG_VERSION`).

## `GET /v1/models`

Lists all available models across providers in OpenAI-compatible format. The gateway aggregates each provider's `supported_models()` and tags each model with its owning provider. Supported providers include OpenAI, Anthropic, Azure OpenAI, Google Vertex AI, and AWS Bedrock.

**Response body:**

```json
{
  "object": "list",
  "data": [
    {
      "id": "gpt-4o",
      "object": "model",
      "created": 0,
      "owned_by": "openai"
    },
    {
      "id": "claude-sonnet-4-20250514",
      "object": "model",
      "created": 0,
      "owned_by": "anthropic"
    },
    {
      "id": "gpt-4o",
      "object": "model",
      "created": 0,
      "owned_by": "azure"
    },
    {
      "id": "gemini-2.5-pro",
      "object": "model",
      "created": 0,
      "owned_by": "vertex"
    },
    {
      "id": "anthropic.claude-sonnet-4-20250514-v1:0",
      "object": "model",
      "created": 0,
      "owned_by": "bedrock"
    }
  ]
}
```

- `id` — model identifier.
- `object` — always `model`.
- `created` — currently `0` (not populated).
- `owned_by` — the provider name that owns the model.

## `POST /v1/chat/completions`

Accepts a JSON `ChatRequest` and returns an OpenAI-compatible `ChatResponse`. Set `"stream": true` to receive a Server-Sent Events (SSE) stream.

### Request

Non-streaming example:

```json
{
  "model": "gpt-4o",
  "messages": [
    { "role": "system", "content": "You are a helpful assistant." },
    { "role": "user", "content": "Hello, world!" }
  ],
  "max_tokens": 1024,
  "temperature": 0.7,
  "stream": false
}
```

Fields:

| Field         | Type     | Description |
|---------------|----------|-------------|
| `model`       | `string` | Model identifier (must be supported by the routed provider). |
| `messages`    | `array`  | `{ "role": "system" \| "user" \| "assistant" \| "tool", "content": string, "name"?: string }`. **Must not be empty.** |
| `max_tokens`  | `int`    | Optional max tokens. |
| `temperature` | `float`  | Optional sampling temperature. |
| `stream`      | `bool`   | When `true`, returns an SSE stream. |

### Validation

- **Empty `messages`** — the handler rejects a request whose `messages` array is empty with a `400` validation error (`GatewayError::Serialization`, `serialization_error`).

### Non-streaming response

```json
{
  "id": "req_abc123",
  "object": "chat.completion",
  "created": 1710000000,
  "model": "gpt-4o",
  "choices": [
    {
      "index": 0,
      "message": {
        "role": "assistant",
        "content": "Hello! How can I help you today?"
      },
      "finish_reason": "stop"
    }
  ],
  "usage": {
    "prompt_tokens": 25,
    "completion_tokens": 12,
    "total_tokens": 37
  }
}
```

- `created` is a Unix timestamp (`response.created_at.timestamp()`). The value above is illustrative.
- `finish_reason` is always `stop`.
- `usage` reports `prompt_tokens`, `completion_tokens`, and `total_tokens`.

### Streaming response (SSE)

Set `"stream": true`:

```bash
curl -N http://localhost:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -H 'Authorization: Bearer <key>' \
  -d '{"model": "gpt-4o", "messages": [{"role": "user", "content": "Hi"}], "stream": true}'
```

Response — each chunk is a `data:` event followed by a blank line, and the stream always terminates with the `[DONE]` sentinel:

```text
data: {"id":"chunk_1","object":"chat.completion.chunk","created":1710000000,"model":"gpt-4o","choices":[{"index":0,"delta":{"role":"assistant","content":"Hi"},"finish_reason":null}]}

data: {"id":"chunk_2","object":"chat.completion.chunk","created":1710000000,"model":"gpt-4o","choices":[{"index":0,"delta":{"role":"assistant","content":" there"},"finish_reason":null}]}

data: [DONE]
```

- Each chunk carries `id`, `object` (`chat.completion.chunk`), `created`, `model`, and a `choices[0].delta` with `role` and `content`, plus `finish_reason`.
- The stream is terminated with a final `data: [DONE]` event.
- Mid-stream errors are emitted as an SSE error event (the HTTP status cannot change after streaming starts):

```text
data: {"error": {"message": "<error detail>"}}
```

## Authentication

Requests may be authenticated with an `Authorization: Bearer <key>` header.

- Configured API keys are listed in `auth.api_keys`. The empty list means **open mode**: any key is accepted.
- When `auth.required` is `true`, a missing or invalid key is rejected with `401 Unauthorized` (`GatewayError::Authentication`, `authentication_error`).
- When `auth.required` is `false`, a missing key is allowed.

The [authentication spec](../openspec/specs/authentication/spec.md) defines these scenarios (valid key accepted, invalid/missing key rejected when required, open mode with empty key list).

> Auth enforcement is wired into the axum pipeline (see the auth spec above); the middleware bypasses `/health` and `/ready`.

## Error mapping

Errors are converted via `GatewayError` → `(StatusCode, Json<Value>)` (see `crates/gateway-core/src/error/mod.rs`). Each error exposes a stable machine-readable `error_type`.

| HTTP | `error_type`             | `GatewayError` variant  | Description |
|------|--------------------------|-------------------------|-------------|
| `400` | `model_not_supported`    | `ModelNotSupported`     | Model not supported by the provider. |
| `400` | `serialization_error`    | `Serialization`         | Malformed request body or empty messages. |
| `401` | `authentication_error`   | `Authentication`        | Invalid or missing API key (when auth required). |
| `404` | `provider_not_found`     | `ProviderNotFound`      | Requested provider is not configured. |
| `429` | `rate_limit_exceeded`    | `RateLimitExceeded`     | Provider or per-key rate limit exceeded. |
| `500` | `configuration_error`    | `Configuration`         | Gateway configuration error. |
| `500` | `internal_error`         | `Internal`              | Unexpected internal error. |
| `502` | `network_error`          | `Network`               | Network error contacting the upstream provider. |
| `502` | `stream_closed`          | `StreamClosed`          | Upstream stream closed unexpectedly. |
| `502` | `provider_error`         | `Provider`              | Error from the upstream provider. |
| `504` | `request_timeout`        | `Timeout`               | Upstream provider request timed out. |

**Retryable errors** (`is_retryable()` returns `true`): `Timeout`, `Network`, `StreamClosed`.

Per the [rate-limiting spec](../openspec/specs/rate-limiting/spec.md), rate-limited HTTP requests additionally return a `Retry-After` header:

```text
HTTP/1.1 429 Too Many Requests
Retry-After: 1
```