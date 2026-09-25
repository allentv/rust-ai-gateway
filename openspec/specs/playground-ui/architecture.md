## Purpose

Document the frontend architecture for the Tributary playground UI — a single-page application embedded in the Rust binary via `rust-embed`.

## Architecture

### Stack
- **Framework**: Preact 10.25.4 with JSX (via Vite)
- **Language**: TypeScript (type safety during development)
- **Build tool**: Vite (fast HMR, tree-shaking, minification)
- **Package manager**: pnpm
- **Backend**: Existing axum JSON REST APIs — no backend changes required for frontend features

### Build Pipeline
```
TypeScript source (src/) → Vite build → Static JS/CSS (dist/) → rust-embed serves from binary
```

- **Dev**: `pnpm dev` — Vite dev server with HMR (localhost:5173)
- **Build**: `pnpm build` — outputs to `dist/` (~19KB gzipped)
- **Integration**: `cargo build` picks up `dist/` via `rust_embed #[folder = "dist/"]`
- **Mise task**: `mise run ui-build` runs `cd crates/gateway-api/src/ui && pnpm build`

### File Structure
```
crates/gateway-api/src/ui/
├── src/                        # TypeScript source
│   ├── app.tsx                 # Root component, mounts views by route
│   ├── api.ts                  # Auth, fetch helpers, toast, utilities
│   ├── router.ts               # Hash-based SPA routing
│   ├── global.d.ts             # Preact JSX type declarations
│   └── components/
│       ├── toast.tsx            # Toast notification
│       ├── login.tsx            # Login form
│       ├── header.tsx           # Navigation header
│       ├── chat.tsx             # Chat interface with streaming
│       ├── keys.tsx             # API key management
│       ├── users.tsx            # User listing
│       ├── usage.tsx            # Usage dashboard
│       ├── operations.tsx       # Operations dashboard
│       └── providers.tsx        # Provider management
├── index.html                  # Vite entry point
├── styles.css                  # All CSS (dark theme, layout, components)
├── vite.config.ts              # Vite config (Preact JSX, build output)
├── tsconfig.json               # TypeScript config
├── package.json                # pnpm dependencies
├── dist/                       # Build output (gitignored, served by rust-embed)
│   ├── index.html
│   └── assets/
│       ├── app-[hash].js
│       └── styles-[hash].css
└── mod.rs                      # rust-embed serves from dist/
```

### Routing
Hash-based SPA routing (`#/keys`, `#/users`, etc.). Route → view mapping in `router.ts`. Auth check redirects to `/login` if no token.

### Data Flow
1. Component mounts → `useEffect` calls `apiJson()` (fetch + JSON)
2. State updates via `useState` → Preact re-renders affected DOM
3. No global state store — each component manages its own data
4. Streaming: `fetch()` with `stream: true`, reader loop updates state per chunk

### Authentication
JWT stored in `localStorage`. `apiFetch()` attaches `Authorization: Bearer` header. `getUserRole()` decodes JWT for RBAC (admin-only tabs).

### Dependencies
All dependencies are bundled via Vite (no CDN):
- `preact` (~4KB) — UI framework
- `marked` (~14KB) — markdown rendering

Fully self-contained — works offline/airgapped without CDN.

### Provider Name Detection
Model-to-provider mapping via prefix matching in `chat.js`: `gpt*` → OpenAI, `claude*` → Anthropic, `gemini*` → Google, `llama*` → Meta, `mistral*` → Mistral. Fallback: "Unknown".

## Backend API Extensions

New endpoints added to support UI features:

| Endpoint | Method | Purpose |
|---|---|---|
| `/v1/keys/:id/requests` | GET | Last 10 requests for a key (stub) |
| `/v1/errors/stats` | GET | Error rate and recent errors (stub) |
| `/v1/providers/health` | GET | Health status for all providers |
| `/v1/providers/:name/health` | POST | Trigger live health check (reqwest probe) |

Stubs return empty data — real implementation requires telemetry/storage integration.

## Non-Goals
- Global state management (overkill for admin UI)
- Server-side rendering (static files only)
- SSR/hydration (static SPA only)
