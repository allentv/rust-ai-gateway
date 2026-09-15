# Pluggable Cache Architecture

## Purpose
Provide a trait-based cache layer that allows users to configure their preferred backend (Redis, Valkey, in-memory, or custom implementations) through a common interface, enabling flexible caching strategies across deployments.

## Requirements

### Requirement: CacheBackend trait
- The gateway MUST define a `CacheBackend` trait with async methods: `get`, `set`, `delete`, `exists`, `increment`, `clear`, and `stats`.
- The trait MUST be `Send + Sync` for concurrent access.
- All methods MUST return `Result` with `CacheError` for failures.

#### Scenario: CacheBackend trait is implemented
- **WHEN** a cache backend implements the `CacheBackend` trait
- **THEN** it provides get, set, delete, exists, increment, clear, and stats methods

### Requirement: In-memory backend (moka)
- The gateway MUST ship an in-memory backend using `moka::sync::Cache`.
- Configuration MUST support `max_size` and `ttl_seconds`.
- A disabled cache MUST be a no-op (get returns miss, set stores nothing).

#### Scenario: In-memory cache get/set
- **WHEN** a value is set with a key and TTL
- **THEN** get returns the value until TTL expires, then returns miss

#### Scenario: In-memory cache max size
- **WHEN** the cache reaches max_size
- **THEN** least-recently-used entries are evicted

### Requirement: Redis/Valkey backend
- The gateway MUST ship a Redis/Valkey backend using `fred` client.
- Configuration MUST support `url`, `password`, `database`, `pool_size`, and `key_prefix`.
- The backend MUST support connection pooling.

#### Scenario: Redis cache get/set
- **WHEN** a value is set with a key and TTL
- **THEN** get returns the value until TTL expires in Redis

#### Scenario: Redis connection pooling
- **WHEN** multiple concurrent requests access the cache
- **THEN** connections are reused from the pool

### Requirement: Cache factory
- The gateway MUST provide a `CacheFactory` that creates backends based on configuration.
- The factory MUST support `memory`, `redis`, and `valkey` backend types.
- Unknown backend types MUST return `CacheError::UnsupportedBackend`.

#### Scenario: Factory creates memory backend
- **WHEN** config specifies `backend: "memory"`
- **THEN** the factory returns a `MemoryCache` instance

#### Scenario: Factory creates redis backend
- **WHEN** config specifies `backend: "redis"`
- **THEN** the factory returns a `RedisCache` instance

#### Scenario: Factory rejects unknown backend
- **WHEN** config specifies an unknown backend type
- **THEN** the factory returns `CacheError::UnsupportedBackend`

### Requirement: Separate cache instances
- The gateway MUST support separate cache instances for: response cache, rate limit state, and session cache.
- Each instance CAN use a different backend type.

#### Scenario: Separate cache instances
- **WHEN** response cache uses memory and rate limit uses redis
- **THEN** each operates independently with its own backend

### Requirement: Cache configuration
- Configuration MUST support per-instance backend selection with backend-specific options.
- Redis configuration MUST support environment variable substitution for sensitive values.

#### Scenario: Cache config with memory backend
- **WHEN** cache config specifies `backend: "memory"` with `max_size` and `ttl_seconds`
- **THEN** the cache initializes with those parameters

#### Scenario: Cache config with redis backend
- **WHEN** cache config specifies `backend: "redis"` with `url` and `password`
- **THEN** the cache connects to Redis with those credentials

### Requirement: Custom backend support
- Users MUST be able to implement the `CacheBackend` trait for custom backends.
- Custom backends MUST integrate via the factory pattern.

#### Scenario: Custom backend implementation
- **WHEN** a user implements `CacheBackend` for their custom storage
- **THEN** it can be used alongside built-in backends
