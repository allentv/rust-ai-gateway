# Persistence Layer Specification

## Purpose
Provide a shared database abstraction for the gateway — pluggable backend (SQLite, PostgreSQL, MySQL), connection pooling, and migration framework — so all features that need persistent storage build on the same infrastructure.

## Requirements

### Requirement: Pluggable storage backend
- The gateway MUST define a `StorageBackend` trait with async methods for database access.
- The gateway MUST ship three built-in backends: `sqlite` (embedded, default), `postgres`, and `mysql` — all using SQLx.
- The backend MUST be selectable via `storage.backend` in configuration (default: `"sqlite"`).
- SQLite MUST be embedded (zero external services required) and suitable for single-instance deployments.
- PostgreSQL and MySQL backends MUST support connection pooling and configurable connection URLs.
- The `StorageBackend` trait MUST be `Send + Sync` for concurrent access.
- Unknown backend types MUST return a configuration error at startup.

#### Scenario: Default SQLite backend
- **WHEN** config specifies `storage.backend: "sqlite"` or omits `storage.backend`
- **THEN** the gateway uses an embedded SQLite database

#### Scenario: PostgreSQL backend
- **WHEN** config specifies `storage.backend: "postgres"` with `storage.database_url: "postgres://..."`
- **THEN** the gateway connects to PostgreSQL

#### Scenario: MySQL backend
- **WHEN** config specifies `storage.backend: "mysql"` with `storage.database_url: "mysql://..."`
- **THEN** the gateway connects to MySQL

#### Scenario: Unsupported backend
- **WHEN** config specifies an unknown backend type
- **THEN** the gateway returns a configuration error at startup

### Requirement: Storage configuration
- The `storage` config section MUST support: `backend` (string), `database_url` (string, for postgres/mysql), `database_path` (string, for sqlite, default `"gateway.db"`), `max_connections` (u32, default 5 for sqlite, 10 for postgres/mysql).
- Sensitive values in `database_url` MUST support `${ENV_VAR}` substitution.
- SQLite MUST use WAL mode for concurrent read/write performance.

#### Scenario: SQLite config with defaults
- **WHEN** config has no `storage` section
- **THEN** the gateway uses SQLite with `gateway.db` in the working directory

#### Scenario: PostgreSQL config
- **WHEN** config specifies `storage.backend: "postgres"` and `storage.database_url`
- **THEN** the gateway connects to PostgreSQL with the specified URL

#### Scenario: Env var substitution
- **WHEN** `database_url` contains `${DB_PASSWORD}`
- **THEN** the gateway resolves the environment variable before connecting

### Requirement: Connection pool
- The gateway MUST initialize a connection pool at startup and share it across all features via `AppState`.
- Pool size MUST be configurable via `storage.max_connections`.
- The pool MUST be `Clone` and `Send + Sync` for concurrent handler access.
- If the database is unreachable at startup, the gateway MUST log an error and exit (fail-fast).

#### Scenario: Pool initialized at startup
- **WHEN** the gateway starts with valid storage config
- **THEN** a connection pool is created and available in `AppState`

#### Scenario: Database unreachable at startup
- **WHEN** the gateway starts and cannot connect to the configured database
- **THEN** the gateway logs an error and exits with non-zero status

### Requirement: Migration framework
- The gateway MUST auto-apply pending SQLx migrations on startup before accepting requests.
- Each feature that uses the database MUST provide its own migration files in a convention directory.
- Migrations MUST be idempotent — running them twice MUST NOT cause errors.
- The gateway MUST log each migration applied.

#### Scenario: First startup creates schema
- **WHEN** the gateway starts with an empty database
- **THEN** all migration files are applied and the schema is created

#### Scenario: Upgrade applies pending migrations
- **WHEN** the gateway starts with a database from a previous version
- **THEN** only pending (unapplied) migrations are run

#### Scenario: Migrations idempotent
- **WHEN** the gateway restarts with no new migrations
- **THEN** no migrations are applied and no errors occur

### Requirement: SQLite embedded mode
- SQLite MUST be the default backend requiring zero external services.
- The database file MUST be created in the gateway's working directory (configurable via `storage.database_path`).
- SQLite MUST use WAL mode.
- The SQLite backend MUST handle database file creation, schema initialization, and concurrent read access.

#### Scenario: SQLite database created automatically
- **WHEN** the gateway starts with SQLite backend and no database file exists
- **THEN** the file is created, schema is applied, and the gateway is ready

#### Scenario: SQLite concurrent reads
- **WHEN** multiple requests hit the gateway simultaneously
- **THEN** auth lookups and key reads proceed concurrently without blocking

### Requirement: PostgreSQL support
- PostgreSQL MUST be available as an opt-in backend via the `postgres` cargo feature.
- Configuration MUST support `database_url` with standard PostgreSQL connection strings.
- Connection pooling MUST use `sqlx`'s built-in pool.
- All gateway schema migrations MUST be compatible with PostgreSQL syntax.

#### Scenario: PostgreSQL connection
- **WHEN** config specifies `storage.backend: "postgres"` with a valid URL
- **THEN** the gateway connects and applies migrations

### Requirement: MySQL support
- MySQL MUST be available as an opt-in backend via the `mysql` cargo feature.
- Configuration MUST support `database_url` with standard MySQL connection strings.
- Connection pooling MUST use `sqlx`'s built-in pool.
- All gateway schema migrations MUST be compatible with MySQL syntax.

#### Scenario: MySQL connection
- **WHEN** config specifies `storage.backend: "mysql"` with a valid URL
- **THEN** the gateway connects and applies migrations
