## Purpose

Extend API key management with per-key rate limit configuration and enhanced key metadata.

## MODIFIED Requirements

### Requirement: Key creation with rate limits
- The key creation form MUST include an optional rate limit field (requests per minute).
- Rate limit MUST be sent in the creation request body as `rate_limit`.
- Rate limit MUST be displayed in the key list table.
- Rate limit MUST be editable after creation (via edit button).

#### Scenario: Create key with rate limit
- **WHEN** a user creates a key with rate limit set to 100
- **THEN** the key is created with `rate_limit: 100` and displayed in the list

#### Scenario: Create key without rate limit
- **WHEN** a user creates a key without setting a rate limit
- **THEN** the key uses the global rate limit (null in the response)

#### Scenario: Edit rate limit
- **WHEN** a user clicks "Edit" on a key and changes the rate limit
- **THEN** the rate limit is updated and reflected in the list

### Requirement: Enhanced key metadata
- The key creation form MUST include an optional metadata field (JSON).
- Metadata MUST be displayed in an expandable row in the key list.
- Metadata MUST be editable after creation.

#### Scenario: Create key with metadata
- **WHEN** a user creates a key with metadata `{"env": "production"}`
- **THEN** the metadata is stored and accessible via the API

#### Scenario: View metadata
- **WHEN** a user expands a key row
- **THEN** the metadata JSON is displayed formatted

### Requirement: Key usage history
- Each key MUST have an expandable section showing the last 10 requests.
- The request history MUST include: timestamp, model used, tokens consumed, latency, status.
- Request history MUST be fetched from a new endpoint `GET /v1/keys/:id/requests`.

#### Scenario: View key requests
- **WHEN** a user expands a key row
- **THEN** the last 10 requests are displayed with metadata

#### Scenario: No request history
- **WHEN** a key has no requests
- **THEN** the expandable section shows "No requests yet"
