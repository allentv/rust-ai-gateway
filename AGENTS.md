# Tributary Gateway — AI Session Guidelines

This document provides guidelines for AI sessions working on the Tributary Gateway project. It covers project conventions, code style, testing requirements, and best practices.

## Project Context

The Tributary Gateway is a high-throughput, low-latency proxy service built with Rust's async ecosystem. It routes requests across multiple AI providers (OpenAI, Anthropic, Azure OpenAI, Google Vertex AI, AWS Bedrock) with unified APIs, rate limiting, caching, and observability.

## Workspace Structure

```
tributary-gateway/
├── Cargo.toml                    # Workspace root
├── .mise.toml                    # mise configuration (toolchain + tasks)
├── crates/
│   ├── gateway-core/             # Core library: providers, routing, middleware
│   │   └── AGENTS.md             # Core crate context
│   ├── gateway-api/              # HTTP API layer (axum handlers)
│   │   └── AGENTS.md             # API crate context
│   ├── gateway-cli/              # CLI tool for configuration and management
│   │   └── AGENTS.md             # CLI crate context
│   ├── gateway-config/           # Configuration schemas and validation
│   │   └── AGENTS.md             # Config crate context
│   └── gateway-events/           # Event bus, plugins, webhooks, subscriptions
│       └── AGENTS.md             # Events crate context
├── docs/
│   ├── implementation-plan.md    # Detailed implementation plan
│   └── initial-idea.md           # Initial project idea
├── openspec/
│   ├── specs/                    # Behavioral requirements (source of truth)
│   └── changes/                  # Active implementation changes
├── .agents/
│   ├── rules.md                  # Project rules and conventions
│   ├── commands/                 # Agent command definitions
│   └── skills/                   # Agent skill definitions
├── AGENTS.md                     # This file (links to crate-level AGENTS.md)
└── RUNBOOK.md                    # Project runbook
```

## Code Style & Conventions

### Rust Edition

- **Edition**: 2021

### Formatting

- Use `cargo fmt` before committing — all code must be formatted
- Run `cargo fmt --check` to verify formatting

### Linting

- Use `cargo clippy --workspace` — fix all warnings before committing
- Run `cargo clippy --workspace -- -D warnings` to enforce

### Error Handling

- Use `thiserror` for library error types
- Use `anyhow` for application-level errors
- All `GatewayError` variants must map to appropriate HTTP status codes

### Async

- Use `tokio` as the async runtime
- Use `async-trait` for async trait methods

### Serialization

- Use `serde` with derive macros for all serializable types

### Logging

- Use `tracing` (not `log`) for all logging and instrumentation

### Naming

- Follow Rust API Guidelines:
  - `snake_case` for functions/variables
  - `CamelCase` for types
  - `SCREAMING_SNAKE_CASE` for constants

### main.rs Line Limit

- **MAX 80 lines** per `crates/*/src/main.rs` — enforced by CI
- `main.rs` is for orchestration only: parse CLI args, build state, wire the router, run the server
- Middleware, handlers, router construction, and business logic belong in library modules (`src/middleware.rs`, `src/router.rs`, `src/handlers/`, etc.)
- Add a header comment at the top of each main.rs explaining where logic lives

## Testing Requirements

### General Rules

- Run `cargo test --workspace` to execute all tests
- Run `cargo test -p <crate-name>` to test a specific crate
- **Tests use inline `#[cfg(test)] mod tests`** — each module with tests has the test block at the bottom of the source file:
  ```rust
  // src/foo.rs — production code above

  #[cfg(test)]
  mod tests {
      use super::*;

      #[test]
      fn test_example() { ... }
  }
  ```
  - Keep tests in the same file as the code they test
  - Shared test helpers go inside the same `#[cfg(test)] mod tests` block
  - If a test module exceeds 400 lines, split into sub-modules within the same inline block
- When modifying code, ensure all existing tests still pass
- Add tests for new functionality where practical

### Test Commands

```bash
# Run all tests
mise run test

# Run all tests with output
mise run test-output

# Run tests for a specific crate
mise run test-crate gateway-core
```

### On-Demand Proof Harnesses (Kani)

`crates/gateway-core/src/proofs.rs` contains Kani proof harnesses: exhaustive
checks over entire input spaces (all `u32` usage values, all role/team
combinations) rather than sampled tests. They compile only under `cfg(kani)`
and are intentionally **not wired into CI** — run them on demand:

```bash
# One-time setup
cargo install --locked kani-verifier && cargo kani setup

# All harnesses for the crate (first run compiles deps ~15 min; then seconds)
cd crates/gateway-core && cargo kani

# A single harness
cargo kani --harness proofs::known_model_with_tokens_never_costs_zero
```

Rules when adding harnesses:
- Keep `#[kani::unwind(N)]` on every harness — without a cap, the
  symbolic-size `memcmp` produced by branch-merged `Option<&str>` payloads
  never terminates.
- Build inputs from `&'static str` and bounded integer types; avoid
  branch-merged heap `String`s in compared values.

### Test Best Practices

1. **Test file structure**: Inline `#[cfg(test)] mod tests` at the bottom of each source file
2. **Test isolation**: Each test should be independent and not rely on other tests
3. **Test naming**: Use descriptive test names that explain what is being tested
4. **Test coverage**: Aim for high test coverage, especially for core logic
5. **Test assertions**: Use clear assertions with descriptive messages
6. **Test helpers**: Put shared test utilities inside the `#[cfg(test)] mod tests` block

## Build & CI

### Build Commands

```bash
# Development build
mise run build

# Release build
mise run build-release

# Clean build artifacts
mise run clean
```

### Linting & Formatting

```bash
# Format all code
mise run fmt

# Check formatting without modifying files
mise run fmt-check

# Run clippy linter
mise run lint

# Full health check (lint + fmt-check + test)
mise run check
```

### Other Commands

```bash
# Update dependencies
mise run update

# Generate documentation
mise run doc
```

## OpenSpec — Requirements & Work Tracking

OpenSpec is the single source of truth for what the gateway must do and what is being worked on. **Requirements and tasks live here, not in `docs/phase-*.md` (retired).**

- [`openspec/specs/`](openspec/specs/) — behavioral requirements per capability (the "what must be true"). Specs are the contract tests and scenarios must satisfy.
- [`openspec/changes/`](openspec/changes/) — active implementation changes (proposal + spec deltas + task checklists). Design/work is tracked by creating a change here and ticking its `tasks.md` boxes as you go.

Working model: requirements already in a spec are implemented as a change with `skip_specs: true`; genuinely new behavior adds a spec delta. Archive a change with `openspec archive <name>` once its tasks are complete.

## Crate Context Files

Each crate has its own `AGENTS.md` file that provides detailed context about the crate's structure, key types, implementation status, and notes for AI sessions. **Read the relevant `AGENTS.md` before working on a crate** to avoid needing to re-read all source files.

| Crate | AGENTS.md | Summary |
|-------|-----------|---------|
| `gateway-core` | [crates/gateway-core/AGENTS.md](crates/gateway-core/AGENTS.md) | Core library: providers, types, errors, routing, middleware (structs exist, not Tower layers) |
| `gateway-api` | [crates/gateway-api/AGENTS.md](crates/gateway-api/AGENTS.md) | HTTP API layer: axum handlers, SSE streaming, server entry point |
| `gateway-cli` | [crates/gateway-cli/AGENTS.md](crates/gateway-cli/AGENTS.md) | CLI tool: config validation, status, cache management |
| `gateway-config` | [crates/gateway-config/AGENTS.md](crates/gateway-config/AGENTS.md) | Configuration: schemas, validation, YAML/TOML/JSON loading |
| `gateway-events` | [crates/gateway-events/AGENTS.md](crates/gateway-events/AGENTS.md) | Event bus, filtered subscriptions, plugin system, webhook delivery, subscription store |

## Provider Implementation Pattern

When adding a new provider:

1. **Create a new file** in `crates/gateway-core/src/providers/`
2. **Implement the `Provider` trait** from `traits.rs`
3. **Add the provider to the `mod.rs` re-exports**
4. **Add configuration schema** in `gateway-config/src/schema/` (split by domain: `core.rs`, `auth.rs`, `events.rs`, `observability.rs`)
5. **Update validation logic** in `gateway-config/src/validation/mod.rs`

### Provider Trait

```rust
#[async_trait]
pub trait Provider: Send + Sync {
    async fn complete_chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError>;
    async fn stream_chat(&self, request: ChatRequest) -> Result<ChatStream, ProviderError>;
    fn name(&self) -> &str;
    fn supports_streaming(&self) -> bool;
}
```

## Configuration

- Configuration supports both YAML and TOML formats
- Environment variables can be referenced as `${VAR_NAME}`
- Config validation is done in `gateway-config/src/validation/mod.rs`
- Schema definitions are in `gateway-config/src/schema/` (modular: `core.rs`, `auth.rs`, `events.rs`, `observability.rs`)

### Configuration Example

```yaml
server:
  host: "0.0.0.0"
  port: 8080
  workers: 4

providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4
      - gpt-3.5-turbo
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000
```

## Dependencies

- Prefer workspace-level dependency definitions in root `Cargo.toml`
- Use `workspace = true` in individual crate `Cargo.toml` files for shared deps
- Avoid adding unnecessary dependencies — justify each new dependency

## Async Safety Rules

These are critical for this codebase — the gateway is heavily async with tokio.

### Cancel Safety
- Futures used in `tokio::select!` branches **must** be cancellation-safe. When `select!` drops a branch, any partially-read buffer or accumulation inside that future is silently lost.
- `mpsc::Receiver::recv()`, `watch::Receiver::changed()`, `tokio::time::sleep`, `AsyncRead::read()` — cancel-safe.
- `AsyncRead::read_exact()`, `read_to_end()`, collecting into a `Vec` inside a future — **not** cancel-safe. Move state outside the `select!` loop.

### No Locks Across `.await`
- **Never** hold a `Mutex`/`RwLock` guard across an `.await` point — causes deadlocks and starvation.
- Pattern: clone data out of the guard, drop the guard, then do async work.
- Prefer `std::sync::Mutex` for quick non-awaiting operations (faster, no async overhead).

### Clone Before Await
- Holding `!Send` values (like `std::sync::MutexGuard`) or non-`Sync` borrows across `.await` makes futures `!Send`. Clone `Arc` data before `.await` to avoid this.
- Clone only what you need, not the entire `Arc<T>` contents.

### Graceful Shutdown
- Use `tokio_util::sync::CancellationToken` for cooperative shutdown, not `AtomicBool` flags.
- Dropping a `JoinHandle` does **not** cancel the task — it detaches. Use `CancellationToken` + `select!`.

## Numeric & Memory Safety

### Integer Overflow
- Never rely on debug-panics or release-wrapping for integer arithmetic. Use explicit methods:
  - `checked_add`/`checked_sub` — returns `None` on overflow (propagate error)
  - `saturating_add`/`saturating_sub` — clamps at type bounds
  - `wrapping_add`/`wrapping_sub` — intentional modular arithmetic
- Token counts (`u32`) and cost calculations (`u64`) should use `saturating_*` or `checked_*`.

### Casting
- Never use `as` for narrowing integer casts (`u32 as u8` silently truncates). Use `TryFrom`/`try_into()`.
- Use `From`/`into()` for widening casts (always lossless, compile-time verified).

### `mem::take` / `mem::replace`
- Use `std::mem::take(&mut self.field)` to move a value out of `&mut self` without cloning — swaps with `Default::default()`.
- Use `mem::replace` when the replacement isn't `Default`.
- Common pattern: draining a buffer, transitioning state machines, extracting from `Option<T>` via `.take()`.

### `with_capacity`
- Use `Vec::with_capacity(n)`, `HashMap::with_capacity(n)` when the size is known or estimable — avoids reallocation in loops.

## API Design Patterns

### `#[must_use]`
- Mark builder methods, pure functions, and types where ignoring the result is a bug with `#[must_use]`.
- Builder pattern: every `self`-consuming method returning `Self` should be `#[must_use]`.

### `#[non_exhaustive]`
- Use `#[non_exhaustive]` on public enums and structs for forward compatibility — allows adding variants/fields without breaking downstream.

### Parse, Don't Validate
- At API boundaries, parse input into validated types immediately. Don't pass raw strings around and validate later.
- Example: `ApiKey::parse(raw)` at the auth middleware boundary, not `validate_api_key_format(&raw)` returning bool.

### Error Context
- Add context to errors at each propagation site: `.context("loading config")` or `.with_context(|| format!("loading {}", path))`.
- Use `with_context()` (lazy) when the message includes runtime data; `context()` for static strings.

## Common Pitfalls

### Streaming

- The gateway must handle SSE streaming without buffering
- Use `reqwest`'s streaming capabilities
- Implement `Stream` for SSE responses
- Use `tokio::sync::mpsc` for streaming relay

### Error Mapping

- All `GatewayError` variants must map to appropriate HTTP status codes
- Implement `From<GatewayError> for (StatusCode, Json<Value>)`

### Provider Isolation

- Each provider implementation should be self-contained
- Do not depend on other providers

### Config Validation

- Configuration must be validated at startup, not at request time
- Use `gateway-config/src/validation/mod.rs` for validation logic

## Performance Considerations

1. **Zero-copy parsing** - Use `bytes::Bytes` for request/response bodies
2. **Connection pooling** - `reqwest` connection pool for provider API calls
3. **Memory efficiency** - `Arc`, `RwLock`, and `ArcStr` for shared state
4. **Async I/O** - Non-blocking I/O with tokio
5. **Streaming** - Byte-streaming responses without buffering
6. **Concurrency** - Leverage Rust's fearless concurrency with async

## Development Workflow

### For AI Sessions

1. **Understand the task**: Read the task description and understand the requirements
2. **Explore the codebase**: Use `read_file`, `search_files`, and `list_files` to understand the project structure
3. **Check existing code**: Look for similar patterns and implementations
4. **Implement changes**: Make changes following the code style and conventions
5. **Test changes**: Run `mise run test` to verify changes (89 tests across workspace)
6. **Lint and format**: Run `mise run lint` and `mise run fmt` to ensure code quality
7. **Commit changes**: Follow the project's commit message conventions

### Common Tasks

#### Adding a New Provider

1. Create a new file in `crates/gateway-core/src/providers/`
2. Implement the `Provider` trait
3. Add the provider to `mod.rs`
4. Add configuration schema in `gateway-config/src/schema/` (split by domain)
5. Update validation in `gateway-config/src/validation/mod.rs`
6. Add tests for the new provider

#### Adding Middleware

1. Create a new file in `crates/gateway-core/src/middleware/`
2. Implement the middleware using Tower's middleware pattern
3. Add the middleware to the server pipeline
4. Add tests for the middleware

#### Fixing Bugs

1. Understand the bug and reproduce it
2. Locate the relevant code
3. Fix the issue
4. Add tests to prevent regression
5. Run `mise run check` to verify

## Agent Commands

### Build

```bash
# Development build
mise run build

# Release build
mise run build-release
```

### Check

```bash
# Full health check
mise run check
```

### Format

```bash
# Format all code
mise run fmt

# Check formatting
mise run fmt-check
```

### Test

```bash
# Run all tests
mise run test

# Run tests with output
mise run test-output

# Run tests for specific crate
mise run test-crate gateway-core
```

### Lint

```bash
# Run clippy
mise run lint
```

## Skills

### Adding Middleware

- Create a new file in `crates/gateway-core/src/middleware/`
- Implement the middleware using Tower's middleware pattern
- Add the middleware to the server pipeline
- Add tests for the middleware

### Adding Provider

- Create a new file in `crates/gateway-core/src/providers/`
- Implement the `Provider` trait from `traits.rs`
- Add the provider to `mod.rs` re-exports
- Add configuration schema in `gateway-config/src/schema/` (split by domain)
- Update validation in `gateway-config/src/validation/mod.rs`

### Adding Tests

- **Add tests in an inline `#[cfg(test)] mod tests` block at the bottom of the source file**
- Use `use super::*;` at the top of the test module
- Use descriptive test names
- Test edge cases and error conditions
- Ensure tests are independent and isolated

### Debugging Errors

- Check error messages and stack traces
- Use `cargo clippy --workspace` for lint warnings
- Use `cargo fmt --check` for formatting issues
- Use `cargo test --workspace` for test failures

## Version Information

- **Rust version**: 1.96.0
- **Cargo version**: 1.96.0
- **Rustfmt version**: 1.9.0-stable
- **Clippy version**: 0.1.96

## Tools

- **mise**: Toolchain manager (version 2026.5.16 or later)
- **cargo**: Rust package manager
- **rustfmt**: Code formatter
- **clippy**: Linter

---

*This document provides guidelines for AI sessions working on the Tributary Gateway project. Keep it updated as the project evolves.*

<!-- graft:start -->
## Graft — repo context graph

This repo is indexed in `graft/`: small linked markdown nodes that explain each
system and carry exact file:line spans, kept in sync with the code through git.

For ANY task here — understanding how something works, finding where code lives,
or scoping a change — get context from the graph before grepping or opening
source files. Re-ask freely (it's cheap) and reuse literal identifiers you
already have (symbol, error string, file name) as the query. New to this repo?
Run `graft map` first — a token-budgeted orientation (dir clusters, hubs,
hotspots), no LLM, no key.

- Run `graft ask "<your question>" --source` → ranked nodes with the relevant
  code spans inlined (each hit's ≤8-line crux by default; `--full` for whole
  definitions when the crux isn't enough). Match the tool to the task shape:
  for understanding or editing, the top node IS the answer — cite its
  `covers:` file:line spans and edit straight from `--source`. For
  exhaustive tasks ("every occurrence / every caller of this pattern"), ranked
  results are top-N, not complete — run `graft grep "<literal>"` instead
  (exhaustive over indexed files, grouped by enclosing symbol), falling back
  to raw `grep -rn` only for unindexed files.
- `graft skeleton <file>` → every definition's signature + span, ~10× cheaper
  than reading the file; use it to skim an API surface.
- `graft callers <symbol>` gives precomputed, exact edges — who calls this.
  Add `--direction out` for what it calls, or `--depth N` to walk
  transitively for the full blast radius. For structural questions, skip
  ranking and use this directly.
- Or browse: `graft/INDEX.md` lists every node; follow the links.
- Monorepos and folders of multiple repos rank fairly across sub-projects —
  hits carry `[scope/]` labels naming which one they're from. Narrow with
  `graft ask "<task>" --in <scope>/` once you know where you're working.

If a returned span is truncated ("+N more lines"), open the file at that exact
range before finalizing. Only open source files when a node genuinely lacks a
needed detail, and then at the exact file:line the node points to — never
re-read whole files.

After big code changes, refresh the graph with `graft build` (deterministic,
no API key, $0).
<!-- graft:end -->
