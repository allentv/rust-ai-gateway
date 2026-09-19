# Cache Instances Wiring

## Purpose
Wire separate `CacheBackend` instances to distinct subsystems (response cache, rate-limit state, session cache) so each operates independently with its own backend type and configuration. Depends on the `pluggable-cache` spec providing the `CacheBackend` trait and `CacheFactory`.

## Status: Planned (blocked on pluggable-cache)

## Requirements

### Requirement: Named cache instances
- The gateway MUST support multiple named cache instances, each backed by an independent `CacheBackend`.
- Each instance MUST be configurable with its own `backend`, `ttl_seconds`, and backend-specific options.
- Instance names MUST include at least: `response`, `rate_limit`, `session`.

#### Scenario: Two instances with different backends
- **WHEN** config defines `response` with `backend: "memory"` and `rate_limit` with `backend: "redis"`
- **THEN** each instance operates independently with its own backend

### Requirement: Response cache instance
- The `response` instance MUST replace the current `ChatCache` moka-only implementation.
- The response cache middleware MUST use the `response` instance from the factory.
- Existing `/v1/cache/stats` and `/v1/cache` (clear) endpoints MUST continue to operate on the `response` instance.

#### Scenario: Response cache with Redis backend
- **WHEN** config sets `response.backend: "redis"` with a valid URL
- **THEN** chat response caching uses Redis, and stats/clear endpoints operate against Redis

### Requirement: Rate-limit state cache
- The `rate_limit` instance MAY replace `governor`'s in-memory state with a `CacheBackend`-backed implementation.
- The rate-limit middleware MUST continue to enforce per-provider RPM limits regardless of backend.
- If no `rate_limit` instance is configured, rate limiting MUST fall back to the current `governor` behavior.

#### Scenario: Rate-limit state in Redis
- **WHEN** config sets `rate_limit.backend: "redis"`
- **THEN** rate-limit counters are stored in Redis, enabling distributed rate limiting across instances

#### Scenario: Rate-limit uses governor fallback
- **WHEN** no `rate_limit` instance is configured
- **THEN** rate limiting uses the existing `governor`-based in-memory limiter

### Requirement: Session cache
- The `session` instance MUST provide a general-purpose key-value cache for session data, conversation context, or provider state.
- The session cache MUST expose `get`, `set`, `delete`, and `clear` operations via an API endpoint or internal interface.
- If no `session` instance is configured, session cache calls MUST be no-ops.

#### Scenario: Session cache with memory backend
- **WHEN** config sets `session.backend: "memory"` with `ttl_seconds: 600`
- **THEN** session data is cached in-memory with a 10-minute TTL

### Requirement: Fallback behavior
- If a named instance is not configured, subsystems MUST fall back to sensible defaults:
  - `response` → in-memory (moka) with default TTL and size
  - `rate_limit` → `governor` in-memory limiter
  - `session` → disabled (no-op)

#### Scenario: Minimal config with defaults
- **WHEN** config only specifies `cache.enabled: true` with no instance definitions
- **THEN** response cache uses in-memory moka, rate-limit uses governor, session is disabled

### Requirement: Config structure
- Cache config MUST support an `instances` map where each key is an instance name.
- Each instance MUST accept `backend`, and backend-specific options.
- Top-level `enabled`, `ttl_seconds`, `max_size` MUST remain as defaults for the `response` instance for backward compatibility.

```yaml
cache:
  enabled: true
  # Legacy fields apply as defaults to the "response" instance
  ttl_seconds: 3600
  max_size: 10000

  instances:
    response:
      backend: memory  # or redis
      ttl_seconds: 3600
      max_size: 10000

    rate_limit:
      backend: redis
      url: "${REDIS_URL}"
      key_prefix: "rl:"

    session:
      backend: memory
      ttl_seconds: 600
      max_size: 5000
```

#### Scenario: Backward-compatible config
- **WHEN** config uses the flat `cache.enabled`/`ttl_seconds`/`max_size` format
- **THEN** the gateway creates a `response` instance with those values, no other instances
