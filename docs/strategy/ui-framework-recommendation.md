# Web UI Framework Research Report

## Executive Summary

### For the demo playground (current scope)
**Keep the current inline HTML/CSS/JS.** It's ~25KB, zero build pipeline, instant iteration. No framework needed.

### For the full production UI (post-launch)
**Nuxt/Vue is the top recommendation.** It balances ecosystem maturity, DX, and static output for a multi-screen dashboard app with analytics, data tables, and CSV exports. Svelte is the lightweight alternative if bundle size is the priority.

Astro.js is architecturally wrong for both — it's content-first, not SPA-first.

---

## 1. Astro.js Deep Dive

### How it works
- **Static-first**: By default (`output: 'static'`), Astro pre-renders every page to HTML at build time. No JavaScript is shipped unless explicitly requested.
- **Islands Architecture**: Interactive components ("islands") are hydrated individually using `client:*` directives. The rest of the page is static HTML.
- **Built on Vite**: Uses Vite under the hood for dev server and production builds.
- **Multi-framework**: Supports React, Preact, Svelte, Vue, Solid — can even mix them on one page.

### Can it produce a fully static SPA?
- **Technically yes, but it's fighting the grain.** You can use `client:only="vue"` on an entire app shell to skip SSR entirely, or wrap a Vue/Svelte SPA inside an Astro page. But this means:
  - Astro renders an empty shell to HTML, then the JS framework hydrates the whole thing client-side.
  - You're shipping Astro's runtime (~5-10KB) PLUS a framework (Vue ~33KB gzipped, Svelte ~3KB).
  - The island model is designed for content pages where most of the page is static — a dashboard is the opposite (100% interactive).

### Why it's wrong for a dashboard
- **No data table ecosystem**: AG Grid, TanStack Table, Vue datatables — none are Astro-native. You'd use them as islands, defeating Astro's purpose.
- **No built-in state management**: Dashboards need shared reactive state (filters, selections, live data). Astro punts this to your framework choice.
- **No built-in routing for SPAs**: Hash routing or client-side routing requires adapters and workarounds.
- **Analytics dashboards are inherently interactive**: Charts, filters, date pickers, real-time updates — every pixel needs JS.

### Verdict
Astro is excellent for docs sites, blogs, and marketing pages. It's architecturally wrong for a dashboard app where every view is 100% interactive.

---

## 2. Nuxt/Vue — Deep Dive

### What it is
- **Vue 3** + file-based routing + auto-imports + Pinia state management + `nuxt generate` for static output.
- `nuxt generate` produces a fully static SPA (`dist/`) that works with `rust-embed`.

### Why it fits the full production UI

**Dashboard ecosystem:**
- **AG Grid / TanStack Table**: Best-in-class data tables for analytics, CSV export, filtering, sorting.
- **Chart.js / ECharts / ApexCharts**: Rich charting via Vue wrappers (vue-chartjs, vue-echarts).
- **PrimeVue / Vuetify / Naive UI**: Pre-built components — date pickers, dialogs, dropdowns, data tables, menus.
- **CSV export**: `@vueuse/core` has `useClipboard`; `papaparse` for CSV generation; trivial with Vue reactivity.

**Static SPA output:**
```bash
nuxt generate  # produces dist/ with index.html + JS + CSS
```
- Clean `dist/` folder, works with `rust-embed`
- No SSR server needed — all client-rendered
- Code splitting by default (routes lazy-load)

**DX advantages:**
- **Auto-imports**: No import statements for Vue APIs, composables, components
- **File-based routing**: `pages/login.vue` → `/login`, `pages/dashboard.vue` → `/dashboard`
- **Pinia**: Built-in state management, devtools support
- **Vue DevTools**: Excellent debugging, component inspector, state timeline
- **Composition API**: Clean patterns for SSE streaming, polling, reactive data

**Bundle size:**
- Vue runtime: ~33KB gzipped
- Nuxt runtime: ~15-20KB gzipped
- App code: ~10-20KB gzipped
- **Total: ~60-75KB gzipped** (vs ~8-13KB for Svelte, ~45-60KB for React)

### Migration path from playground
The current inline HTML playground works fine for demos. When building the full UI:
1. `npx nuxi init playground-ui` in a new directory
2. Move API helpers (`apiFetch`, SSE parser) into composables
3. Move views into `pages/` directory
4. Add PrimeVue or Vuetify for component library
5. `nuxt generate` → update `rust-embed` path to `dist/`

### Gotchas
- **Nuxt runtime overhead**: ~15-20KB Nuxt runtime on top of Vue. For a demo playground, this is overkill. For a full dashboard, it's negligible.
- **SSG-only caveat**: `nuxt generate` works for SPAs but some Nuxt features expect a server. Stick to client-side data fetching (fetch, $fetch) and avoid server-only features.
- **Code splitting**: Multiple JS chunks by default. For `rust-embed`, this means embedding several files instead of one. Vite config can force single chunk if needed.

---

## 3. Alternatives Comparison

### Vite + Vanilla TypeScript
**Bundle size**: ~5-8KB gzipped

**Pros:**
- Minimal overhead, closest to current inline approach
- Proper build tooling: HMR, tree-shaking, minification
- Natural migration from current code

**Cons:**
- No component model, no reactivity system
- Manual DOM manipulation for complex dashboards
- No ecosystem for charts, tables, date pickers
- **Doesn't scale to a full dashboard app** — you'd end up reinventing what Vue/Svelte provide

### Vite + Vue (without Nuxt)
**Bundle size**: ~33-40KB gzipped

**Pros:**
- Vue component model without Nuxt overhead
- Manual routing with vue-router
- Same ecosystem access as Nuxt

**Cons:**
- No auto-imports, no file-based routing
- More boilerplate than Nuxt for multi-screen apps
- **Just use Nuxt if you're using Vue** — the DX improvements are worth the ~15KB runtime

### Vite + Svelte
**Bundle size**: ~5-10KB gzipped

**Pros:**
- **Smallest bundle of any component framework**
- Compiler-first: no runtime overhead
- Excellent DX with Runes, stores, transitions
- SvelteKit for routing and SSR (optional)

**Cons:**
- Smaller ecosystem than Vue — fewer chart libraries, fewer data table components
- AG Grid has a Svelte wrapper but it's less mature than the Vue one
- Less community content for dashboard patterns
- **Best choice if bundle size is the #1 priority**

### Vite + React/Preact
**Bundle size (React)**: ~45-60KB gzipped
**Bundle size (Preact)**: ~8-12KB gzipped

**Pros:**
- Largest ecosystem, most community content
- Excellent chart/table libraries (Recharts, TanStack Table, AG Grid)

**Cons:**
- React is heavy (42KB gzipped runtime)
- Preact is lighter but ecosystem compatibility isn't perfect
- **Vue is a better fit for this team/project** (Rust gateway, smaller bundle preference)

### Leptos / Yew (Rust WASM)
**Bundle size**: ~200-800KB gzipped

**Pros:**
- Full Rust stack
- Same language as gateway

**Cons:**
- 10-100x larger bundles than JS alternatives
- Slow WASM rebuilds, painful debugging
- No dashboard ecosystem (no AG Grid, no Chart.js, no component libraries)
- SSE streaming requires WASM-specific workarounds
- **Not viable for a customer-facing dashboard**

---

## 4. Constraint Matrix for Full Production UI

| Constraint | Nuxt/Vue | Vite+Svelte | Vite+TS | Astro | React | WASM |
|---|---|---|---|---|---|---|
| Data tables (AG Grid, etc.) | ✅ Excellent | ⚠️ Good | ❌ DIY | ⚠️ Island | ✅ Excellent | ❌ None |
| Charts | ✅ Excellent | ✅ Good | ❌ DIY | ⚠️ Island | ✅ Excellent | ⚠️ Limited |
| CSV export | ✅ Easy | ✅ Easy | ✅ Easy | ✅ Easy | ✅ Easy | ⚠️ Hard |
| Date pickers | ✅ Built-in | ⚠️ Libraries | ❌ DIY | ⚠️ Island | ✅ Many | ❌ None |
| State management | ✅ Pinia | ✅ Stores | ❌ Manual | ❌ Framework | ✅ Zustand | ⚠️ Manual |
| File-based routing | ✅ Built-in | ⚠️ SvelteKit | ❌ Manual | ✅ Built-in | ❌ Manual | ✅ Built-in |
| Auto-imports | ✅ Built-in | ❌ | ❌ | ❌ | ❌ | ❌ |
| Static SPA for rust-embed | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Bundle size (gzipped) | ~60-75KB | ~8-13KB | ~8-13KB | ~17-30KB | ~45-60KB | ~200-800KB |
| Learning curve | Low-Med | Low | Low | Low | Low | High |
| Community/dashboard patterns | Excellent | Good | N/A | Poor | Excellent | Poor |

---

## 5. Bundle Size Comparison

| Approach | JS Bundle (gzipped) | CSS | Total |
|---|---|---|---|
| Vite + Vanilla TS | ~5-8KB | ~3-5KB | **~8-13KB** |
| Vite + Svelte | ~5-10KB | ~3-5KB | **~8-13KB** |
| Vite + Preact | ~8-12KB | ~3-5KB | **~11-17KB** |
| Astro + Vue | ~50-65KB | ~3-5KB | **~53-70KB** |
| Vite + Vue (no Nuxt) | ~33-40KB | ~3-5KB | **~36-45KB** |
| Nuxt/Vue | ~48-58KB | ~3-5KB | **~51-63KB** |
| Vite + React | ~45-60KB | ~3-5KB | **~48-65KB** |
| Leptos (WASM) | ~120-200KB | ~0KB | **~120-200KB** |
| Yew (WASM) | ~150-300KB | ~0KB | **~150-300KB** |

---

## 6. Recommendation

### Two-phase approach

**Phase 1 — Demo playground (current):** Keep the inline HTML/CSS/JS. It's working, it's tiny, it's zero-maintenance. Ship it.

**Phase 2 — Full production UI (post-launch):** Build with **Nuxt/Vue**.
- Rich ecosystem for dashboards (charts, tables, date pickers, CSV export)
- `nuxt generate` produces static output for `rust-embed`
- File-based routing scales to many screens without manual config
- Pinia for shared state across dashboard views
- Vue DevTools for debugging complex reactive state
- If bundle size becomes critical, **Svelte** is the fallback (8-13KB vs 60-75KB)

### Why Nuxt/Vue over Svelte for the full UI
Svelte wins on bundle size. But for a full dashboard with data tables, charts, date pickers, and CSV exports, Vue's ecosystem maturity matters more than saving 50KB. AG Grid's Vue wrapper is production-grade; the Svelte wrapper is younger. PrimeVue has 90+ components ready to use. The Vue community has vastly more dashboard patterns, tutorials, and Stack Overflow answers.

### Why not Astro (reiterated)
Astro's value proposition (ship less JS by pre-rendering static content) is irrelevant when every view needs JavaScript. A dashboard is 100% interactive — there's no "static" content to pre-render. You'd be shipping Astro's runtime + your framework of choice, getting the worst of both worlds.

---

## 7. Migration Path (Nuxt/Vue, Phase 2)

### Target file structure
```
playground-ui/
├── nuxt.config.ts
├── pages/
│   ├── index.vue          # Dashboard home / chat
│   ├── login.vue          # Login page
│   ├── keys.vue           # Key management
│   └── users.vue          # User list (admin)
├── components/
│   ├── ChatMessage.vue    # Chat bubble component
│   ├── KeyTable.vue       # API keys data table
│   ├── UserTable.vue      # Users data table
│   ├── ModelSelector.vue  # Model dropdown
│   └── UsageBar.vue       # Token usage display
├── composables/
│   ├── useAuth.ts         # Token management, JWT decode
│   ├── useApi.ts          # apiFetch helper with auth
│   ├── useSse.ts          # SSE streaming composable
│   └── useModels.ts       # Model list fetch + cache
├── stores/
│   └── auth.ts            # Pinia store for auth state
├── layouts/
│   └── default.vue        # App shell with nav
├── public/
│   └── favicon.ico
├── app.vue                # Root component
└── package.json
```

### Key migration steps
1. Scaffold: `npx nuxi init playground-ui`
2. Add PrimeVue: `npm install @primevue/themes primevue`
3. Move API helpers into composables
4. Create pages from current views
5. `nuxt generate` → copy `dist/` to `crates/gateway-api/src/ui/dist/`
6. Update `rust-embed` path
7. Verify all screens work through the gateway
