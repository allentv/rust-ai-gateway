## Context

The playground UI is a single-file SPA (669 lines) embedded in the gateway binary via `rust-embed`. It currently supports JWT authentication, chat with streaming, model selection, API key CRUD, and user listing. The UI uses vanilla JavaScript with no build step or external dependencies.

The gateway exposes REST endpoints under `/v1/` with axum. Streaming uses SSE with `x-tributary-*` headers for usage tracking.

## Goals / Non-Goals

**Goals:**
- Enhance chat interface with system prompt, parameters, and metadata
- Add markdown rendering for assistant responses
- Add usage and operations dashboards
- Keep single-file architecture (no build step)
- Maintain <100ms additional latency for UI interactions

**Non-Goals:**
- Real-time WebSocket updates (use polling for dashboards)
- Custom theme engine (CSS variables sufficient)
- Mobile-native experience (desktop-first)
- Offline mode

## Decisions

### Markdown Rendering
**Decision**: Use `marked.js` (14KB gzipped) loaded from CDN.

**Alternatives considered**:
- `markdown-it` (32KB) — larger, more features than needed
- Custom parser — maintenance burden, incomplete
- No rendering — poor demo experience

**Rationale**: `marked.js` is the smallest production-ready renderer with GFM support. CDN load avoids bundling; fallback to plain text if CDN unavailable.

### System Prompt Storage
**Decision**: Store system prompt in JavaScript variable (session-only).

**Alternatives considered**:
- localStorage persistence — privacy risk, confusing across sessions
- Server-side storage — requires new endpoint, overkill
- URL parameter — insecure, limited length

**Rationale**: System prompts are often sensitive (contain business logic). Session-only prevents accidental leakage across users/devices.

### Parameter Controls
**Decision**: Horizontal slider for temperature, numeric input for max tokens.

**Alternatives considered**:
- Both sliders — max tokens slider imprecise (0-4096 range)
- Both numeric inputs — temperature slider more intuitive
- Advanced panel — adds complexity, most users use defaults

**Rationale**: Temperature is continuous (slider natural), max tokens is discrete (input natural). Defaults match OpenAI defaults (temp=1.0, no max tokens limit).

### Provider/Latency Display
**Decision**: Parse provider from response headers or model name prefix.

**Alternatives considered**:
- New response header from gateway — requires backend change
- Provider health endpoint — extra round trip
- Model-to-provider mapping in JS — fragile, needs update when providers change

**Rationale**: Model names contain provider prefixes (e.g., `gpt-4` → OpenAI, `claude-*` → Anthropic). Fallback to "Unknown" if unrecognizable. Latency measured client-side (request start to first byte).

### Dashboard Data Fetching
**Decision**: Polling every 30 seconds with manual refresh button.

**Alternatives considered**:
- WebSocket/SSE — complex, requires new endpoint
- Server-Sent Events — one-way, sufficient but adds complexity
- No auto-refresh — poor UX for monitoring

**Rationale**: Polling is simple, reliable, and 30s interval balances freshness vs load. Manual refresh for immediate needs.

### API Endpoint for Aggregate Stats
**Decision**: Extend existing `GET /v1/usage/stats` with query parameters.

**Alternatives considered**:
- New endpoint `/v1/usage/aggregate` — cleaner separation
- Dashboard-specific endpoint — tight coupling

**Rationale**: Existing endpoint already returns stats; adding `period` and `model` filters is backward-compatible. Reduces API surface.

## Risks / Trade-offs

### CDN Dependency
- **Risk**: If CDN is unavailable, markdown rendering fails
- **Mitigation**: Graceful fallback to plain text; optionally embed marked.js in binary (increases binary size by ~14KB)

### Single-File Architecture
- **Risk**: 669 lines growing to ~1500+ lines with new features
- **Mitigation**: Acceptable for embedded UI; consider splitting if >2000 lines

### Client-Side Metrics
- **Risk**: Latency measured client-side includes network overhead
- **Mitigation**: Document as "end-to-end latency"; server-side latency available via telemetry

### Dashboard API Load
- **Risk**: Polling every 30s from multiple admin sessions
- **Mitigation**: Stats are in-memory aggregates, negligible cost; consider caching if >10 concurrent admins
