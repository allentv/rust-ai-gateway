## ADDED Requirements

### Requirement: Usage and cost response headers
- The gateway MUST add response headers with token usage for non-streaming chat completions when metering is enabled: `x-tributary-usage-input-tokens` (prompt tokens), `x-tributary-usage-output-tokens` (completion tokens), and `x-tributary-usage-total-tokens` (total tokens).
- When the `CostEstimate` metric type is enabled, the gateway MUST also add `x-tributary-cost-micros` with the estimated cost of the request in micro-dollars.
- Header emission MUST respect `MeteringConfig.enabled`; disabled metering MUST add no usage or cost headers.
- Streaming responses MUST NOT carry final usage/cost headers (response headers are sent before the stream completes).
- The API server MUST include these header names in CORS `Access-Control-Expose-Headers` so browser clients can read them.

#### Scenario: Headers on non-streaming completion
- **WHEN** a non-streaming chat completion succeeds with metering enabled and the `CostEstimate` metric enabled
- **THEN** the response includes `x-tributary-usage-input-tokens`, `x-tributary-usage-output-tokens`, `x-tributary-usage-total-tokens`, and `x-tributary-cost-micros`

#### Scenario: Metering disabled emits no headers
- **WHEN** metering is disabled in config
- **THEN** responses carry no usage or cost headers

#### Scenario: Cost fallback for unknown model
- **WHEN** the response model is not in the pricing table
- **THEN** the cost header still carries the fallback estimate computed from default pricing

### Requirement: Streaming usage passthrough
- The gateway MUST forward the provider's terminal token-usage chunk in streaming responses when the client requested usage (e.g. `stream_options.include_usage` for OpenAI-compatible providers).
- Usage received from a streamed response MUST be recorded by the cost meter for the serving provider.
- The gateway MUST NOT buffer the streaming body to compute usage itself; streamed usage is recorded only when the provider supplies it.

#### Scenario: Streamed usage forwarded and recorded
- **WHEN** a client streams a chat completion with `stream_options.include_usage`
- **THEN** the final SSE chunk carries the provider's usage and the cost meter records the tokens for the serving provider

#### Scenario: Stream without usage request
- **WHEN** a client streams a chat completion without requesting usage
- **THEN** the response passes through unchanged and no usage is recorded for the stream