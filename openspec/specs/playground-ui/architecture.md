## Purpose

Document the frontend architecture for the Tributary playground UI — a single-page application embedded in the Rust binary via `rust-embed`.

## Architecture

### Stack
- **Runtime**: Preact 10.25.4 + HTM 3.1.1 (loaded from CDN, ~3KB gzipped total)
- **No build step**: All files served as-is by `rust_embed` from `crates/gateway-api/src/ui/`
- **Backend**: Existing axum JSON REST APIs — no backend changes required for frontend features

### File Structure
```
crates/gateway-api/src/ui/
├── index.html              # Shell: loads Preact+HTM CDN, mounts <App/>
├── styles.css              # All CSS (dark theme, layout, components)
└── js/
    ├── api.js              # Auth, fetch helpers, toast, utilities
    ├── router.js           # Hash-based SPA routing
    ├── app.js              # Root component, mounts views by route
    └── components/
        ├── toast.js        # Toast notification
        ├── login.js        # Login form
        ├── header.js       # Navigation header
        ├── chat.js         # Chat interface with streaming
        ├── keys.js         # API key management
        ├── users.js        # User listing
        ├── usage.js        # Usage dashboard
        ├── operations.js   # Operations dashboard
        └── providers.js    # Provider management
```

### Routing
Hash-based SPA routing (`#/keys`, `#/users`, etc.). Route → view mapping in `router.js`. Auth check redirects to `/login` if no token.

### Data Flow
1. Component mounts → `useEffect` calls `apiJson()` (fetch + JSON)
2. State updates via `useState` → Preact re-renders affected DOM
3. No global state store — each component manages its own data
4. Streaming: `fetch()` with `stream: true`, reader loop updates state per chunk

### Authentication
JWT stored in `localStorage`. `apiFetch()` attaches `Authorization: Bearer` header. `getUserRole()` decodes JWT for RBAC (admin-only tabs).

### CDN Dependencies
- `https://cdn.jsdelivr.net/npm/preact@10.25.4/dist/preact.min.js`
- `https://cdn.jsdelivr.net/npm/htm@3.1.1/dist/htm.module.js`

If CDN is unavailable, UI shows blank page. Mitigation: bundle Preact+HTM into binary (~14KB) for offline/airgapped deployments.

## Non-Goals
- TypeScript (no build step constraint)
- Global state management (overkill for admin UI)
- Server-side rendering (static files only)
