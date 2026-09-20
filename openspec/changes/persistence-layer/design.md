## Context

The gateway is a single-binary proxy with no persistent storage. All state is in-memory or config-file-based. Multiple upcoming features (API keys, audit logs, RBAC, user accounts) need durable storage. The project already has a `CacheBackend` trait pattern (memory, Redis, Valkey) that demonstrates how to do pluggable backends — the persistence layer follows the same architecture.

## Goals / Non-Goals

**Goals:**
- Define a `StorageBackend` trait for database access
- Ship SQLite (default, embedded), PostgreSQL, and MySQL backends via SQLx
- Provide config schema (`storage.backend`, `storage.database_url`, `storage.database_path`)
- Initialize connection pool at startup, share via `AppState`
- Auto-apply migrations on startup
- Follow the `CacheBackend` pattern for consistency

**Non-Goals:**
- Implementing any feature-specific schema (API keys, audit logs, RBAC) — those are separate changes
- ORM or query builder abstraction — SQLx queries are written per-backend
- Database replication or clustering
- Connection pool tuning beyond `max_connections`

## Decisions

### D1: Follow the CacheBackend pattern

**Decision**: Define a `StorageBackend` trait in `gateway-core/src/storage/` with the same structural pattern as `CacheBackend` — trait + factory + per-backend implementations.

**Rationale**: The project already has this pattern working for caches. Consistency reduces cognitive load and makes it easy for contributors to add new backends. The trait will have fewer methods than `CacheBackend` (just pool creation and migration execution — individual features write their own SQLx queries against the pool).

### D2: SQLx with feature flags

**Decision**: Use `sqlx` with Cargo feature flags: `sqlite` (default), `postgres` (opt-in), `mysql` (opt-in).

**Rationale**: SQLite should be available in all builds (it's embedded). PostgreSQL and MySQL add system library dependencies (`libpq-dev`, `libmysqlclient-dev`) that not every builder needs. Feature flags let CI build and test all three while keeping the default build lightweight.

**Trade-off**: Three backends means three migration dialects to test. Mitigated by SQLx's migration system and keeping migrations simple (standard DDL).

### D3: Pool passed via AppState, not global

**Decision**: The connection pool is created in `main.rs` and stored in `AppState`. It is not a global static.

**Rationale**: Matches the existing pattern (all state in `AppState`). Makes testing easier (tests can create their own pool). Avoids global state issues with multiple test instances.

### D4: Fail-fast on startup

**Decision**: If the database is unreachable at startup, the gateway exits with an error.

**Rationale**: A gateway that starts but can't authenticate keys (because the DB is down) would silently reject all requests or fall back to open mode — both dangerous. Fail-fast is safer; operators can check logs and fix the issue before traffic arrives.

### D5: Migrations live alongside the feature that needs them

**Decision**: Each feature provides its own migration files (e.g., `gateway-core/migrations/002_api_keys.sql`). The persistence layer runner executes all pending migrations in filename order.

**Rationale**: Keeps migration ownership with the feature. No central migration file that every change edits. Filename ordering (`001_`, `002_`, ...) ensures deterministic execution.

## Risks / Trade-offs

### R1: System library dependencies
PostgreSQL and MySQL backends require dev libraries at build time. Mitigated by making them opt-in features — default builds only need SQLite.

### R2: SQLx compile-time checks need a live database or offline data
SQLx can check queries at compile time against a real database or against stored metadata (`sqlx prepare`). The offline mode is preferred for CI and contributor builds.

### R3: SQLite concurrent write limitation
SQLite serializes writes. Acceptable for key management (infrequent writes). Users needing high write throughput should use PostgreSQL or MySQL.
