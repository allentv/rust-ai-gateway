# Response Caching

## Purpose
Deduplicate identical chat requests with configurable TTL and maximum size using a high-performance concurrent cache, avoiding repeated provider calls.

## Status: Implemented

### Implementation Summary
- **Cache backend**: pluggable `CacheBackend` trait; default in-memory `moka::future::Cache` with configurable TTL and max size (see `pluggable-cache` spec for Redis/Valkey backends)
- **Middleware**: `axum::middleware::from_fn` pattern wired into the router
- **API endpoints**: `GET /v1/cache/stats`, `DELETE /v1/cache`
- **CLI commands**: `gateway-cli cache stats`, `gateway-cli cache clear`

### Files
- `crates/gateway-core/src/cache/` — `CacheBackend` trait, `MemoryCache`, `RedisCache`, `CacheFactory`
- `crates/gateway-core/src/middleware/mod.rs` — `ChatCache` facade (wraps a `CacheBackend`)
- `crates/gateway-core/src/middleware/cache_layer.rs` — Tower `CacheLayer`/`CacheMiddleware`
- `crates/gateway-api/src/main.rs` — `cache()` middleware function, routes
- `crates/gateway-api/src/handlers/cache.rs` — `cache_stats`, `cache_clear` handlers
- `crates/gateway-cli/src/commands/cache.rs` — CLI commands

## Requirements

### Requirement: Cache with TTL and size bounds
- The gateway MUST provide a response cache backed by `moka::future::Cache`.
- Cache config MUST come from `CacheConfig` (`enabled`, `ttl_seconds`, `max_size`).
- A disabled cache MUST be a no-op (`get` returns miss, `put` stores nothing).

#### Scenario: Cache disabled
- **WHEN** caching is disabled in config
- **THEN** get always misses and put stores nothing

#### Scenario: Cache TTL expires
- **WHEN** a cached entry's TTL elapses
- **THEN** the entry is evicted and a subsequent get misses

### Requirement: Hash-based cache keys
- Cache keys MUST be generated from request fields: model, messages, temperature, and max_tokens.

#### Scenario: Identical requests share a key
- **WHEN** two requests have identical model, messages, temperature, and max_tokens
- **THEN** they produce the same cache key

#### Scenario: Different requests have different keys
- **WHEN** any of model, messages, temperature, or max_tokens differ
- **THEN** the cache keys differ

### Requirement: Cache operations
- The cache MUST support `get`, `put`, `clear`, and `stats`.
- `stats` MUST report `enabled`, `entry_count`, and `weighted_size`.

#### Scenario: Cache hit after put
- **WHEN** a response is put for a request and the same request is fetched
- **THEN** get returns the cached response

#### Scenario: Clear invalidates entries
- **WHEN** `clear` is called
- **THEN** subsequent gets miss

### Requirement: Tower middleware integration
- The cache MUST be exposed as Tower `Service`/`Layer` types wired into the axum pipeline.
- The middleware MUST check the cache before calling the provider and store the response after.
- Only non-streaming responses MUST be cached.

#### Scenario: Cache hit short-circuits provider
- **WHEN** a non-streaming request hits the cache
- **THEN** the middleware returns the cached response without calling the provider

#### Scenario: Streaming responses not cached
- **WHEN** a request has `stream: true`
- **THEN** the response is not stored in the cache