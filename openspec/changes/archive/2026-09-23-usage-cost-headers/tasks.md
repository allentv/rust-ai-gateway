# Tasks

## 1. Provider stream usage

- [x] 1.1 Map OpenAI's terminal usage chunk (`stream_options.include_usage`) into `ChatChunk.usage` instead of `None`; verify provider tests pass and a new test covers parsing the usage-bearing final chunk
- [x] 1.2 Accumulate Anthropic streamed usage (`message_start` input tokens, final `message_delta` output tokens) into the terminal chunk's `ChatChunk.usage`; verify provider tests pass and a new test covers the accumulated usage on the final chunk

## 2. Stream delivery and recording

- [x] 2.1 Confirm `chat.rs` SSE serialization forwards `ChatChunk.usage` in the final chunk; verify with a handler-level test streaming with `include_usage` and asserting the usage payload appears in the SSE body
- [x] 2.2 Record streamed usage in the cost meter for the serving provider when the terminal chunk carries usage; verify a cost_meter_layer test records the streamed tokens for the extension provider

## 3. Response headers

- [x] 3.1 Set `x-tributary-usage-input-tokens`, `x-tributary-usage-output-tokens`, `x-tributary-usage-total-tokens`, and (with `CostEstimate` metric) `x-tributary-cost-micros` on non-streaming responses in `cost_meter_layer.rs`; verify unit tests cover: headers present when enabled, absent when metering disabled, and fallback estimate for unknown models
- [x] 3.2 Verify middleware ordering with the cache layer: cached and fresh non-streaming responses both carry the usage headers where the cost layer applies

## 4. CORS exposure

- [x] 4.1 Add the four `x-tributary-*` header names to `Access-Control-Expose-Headers` in gateway-api's CORS layer; verify a test asserts the expose list contains them

## 5. Spec sync and integration verification

- [x] 5.1 Run `openspec sync-specs` to apply the `usage-cost-headers` delta to `openspec/specs/cost-metering/spec.md`; verify `openspec validate` passes
- [x] 5.2 Run `mise run check` (fmt + lint + full test suite) and `cargo test --workspace`; verify no failures