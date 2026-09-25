## Why

The playground UI is the primary demo surface for customer evaluations. Currently, it lacks critical features that customers expect: system prompt configuration, model parameters, response metadata, and markdown rendering. These gaps make the gateway appear incomplete during demos and reduce confidence in the product. The UI is being migrated from vanilla JS to TypeScript + Vite + Preact for type safety and maintainability as features grow.

## What Changes

- Add system prompt textarea to chat interface
- Add temperature and max tokens controls
- Display provider name and response latency per message
- Render markdown in assistant responses (code blocks, formatting)
- Add conversation clear/reset button
- Surface per-key rate limit configuration in API key management
- Add aggregate usage dashboard tab

## Capabilities

### New Capabilities
- `playground-ui/chat-enhancements`: System prompt, parameters, provider visibility, latency, markdown rendering, conversation management
- `playground-ui/usage-dashboard`: Aggregate usage statistics with time-series visualization
- `playground-ui/provider-management`: List, add, edit, remove, health check, enable/disable providers (UI for `provider-abstraction` API)

### Modified Capabilities
- `playground-ui/api-key-management`: Add rate limit configuration per key
- `playground-ui/operations-dashboard`: Surface cache hit rate, error rates, provider health

## Risks

- Markdown rendering adds client-side dependency (marked.js or similar) — increases bundle size slightly
- Usage dashboard requires new API endpoint for aggregate stats — backend work needed
- Provider health visibility requires telemetry integration — may need new metrics endpoint
