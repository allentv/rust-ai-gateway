## Purpose

Surface operational metrics including cache hit rate, error rates, and provider health to help administrators monitor gateway performance and identify issues.

## MODIFIED Requirements

### Requirement: Operations dashboard tab
- The playground UI MUST include an "Operations" tab in the navigation.
- The operations dashboard MUST be accessible to admin users only.
- Non-admin users MUST NOT see the Operations tab.

#### Scenario: Admin sees operations tab
- **WHEN** an admin user logs in
- **THEN** the "Operations" tab is visible in the navigation

#### Scenario: Non-admin does not see operations tab
- **WHEN** a non-admin user logs in
- **THEN** the "Operations" tab is not visible

### Requirement: Cache statistics display
- The operations dashboard MUST display cache hit rate as a percentage.
- The dashboard MUST display total cache hits and misses.
- The dashboard MUST display cache size and memory usage.
- Cache statistics MUST be fetched from `GET /v1/cache/stats`.

#### Scenario: Cache stats displayed
- **WHEN** a user views the operations dashboard
- **THEN** cache hit rate, hits, misses, and size are displayed

#### Scenario: Cache clear button
- **WHEN** a user clicks "Clear Cache"
- **THEN** the cache is cleared and statistics reset to zero

### Requirement: Error rate monitoring
- The operations dashboard MUST display error rate (errors per minute).
- The dashboard MUST display error breakdown by HTTP status code (4xx, 5xx).
- The dashboard MUST display the last 10 errors with timestamp, endpoint, status, and message.
- Error statistics MUST be fetched from `GET /v1/errors/stats`.

#### Scenario: Error rate displayed
- **WHEN** a user views the operations dashboard
- **THEN** error rate and breakdown are displayed

#### Scenario: View recent errors
- **WHEN** a user expands "Recent Errors"
- **THEN** the last 10 errors are displayed with metadata

### Requirement: Provider health status
- The operations dashboard MUST display health status for each configured provider.
- Provider health MUST include: status (healthy/degraded/unhealthy), last check time, response latency.
- Provider health MUST be fetched from `GET /v1/providers/health`.

#### Scenario: Provider health displayed
- **WHEN** a user views the operations dashboard
- **THEN** each provider shows its health status and last check time

#### Scenario: Provider health check
- **WHEN** a user clicks "Check Health" on a provider
- **THEN** a fresh health check is performed and the status is updated

### Requirement: Real-time updates
- The operations dashboard MUST auto-refresh statistics every 30 seconds.
- The dashboard MUST display a "Last updated" timestamp.
- The dashboard MUST include a manual "Refresh" button.

#### Scenario: Auto-refresh
- **WHEN** the operations dashboard is open
- **THEN** statistics refresh automatically every 30 seconds

#### Scenario: Manual refresh
- **WHEN** a user clicks "Refresh"
- **THEN** statistics are immediately updated
