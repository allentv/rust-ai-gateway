## Purpose

Add a provider management panel to the playground UI for listing, adding, editing, and removing inference providers. Backend API defined in `openspec/specs/provider-abstraction/spec.md` (Provider management API requirement).

## ADDED Requirements

### Requirement: Provider management tab
- The playground UI MUST include a "Providers" tab in the navigation.
- The provider management panel MUST be accessible to admin users only.
- Non-admin users MUST NOT see the Providers tab.

#### Scenario: Admin sees providers tab
- **WHEN** an admin user logs in
- **THEN** the "Providers" tab is visible in the navigation

#### Scenario: Non-admin does not see providers tab
- **WHEN** a non-admin user logs in
- **THEN** the "Providers" tab is not visible

### Requirement: Provider list display
- The provider management panel MUST display a list of all configured providers.
- Each provider entry MUST show: name, base URL, model count, status (enabled/disabled).
- Provider entries MUST include an expandable section showing the model list.
- The list MUST be fetched from `GET /v1/providers`.

#### Scenario: List providers
- **WHEN** a user opens the Providers tab
- **THEN** all configured providers are displayed with metadata

#### Scenario: Empty provider list
- **WHEN** no providers are configured
- **THEN** the panel shows "No providers configured" with an "Add Provider" button

### Requirement: Add provider form
- The provider management panel MUST include an "Add Provider" button.
- Clicking "Add Provider" MUST open a form with fields: name, base URL, API key, models (comma-separated).
- The form MUST validate required fields (name, base URL, API key).
- On submit, the form MUST send `POST /v1/providers` with the configuration.
- On success, the provider list MUST refresh and the form MUST close.

#### Scenario: Add provider
- **WHEN** a user fills in the form and clicks "Add Provider"
- **THEN** the provider is created and appears in the list

#### Scenario: Validation error
- **WHEN** a user submits the form with missing required fields
- **THEN** an error message is displayed and the form is not submitted

### Requirement: Edit provider
- Each provider entry MUST include an "Edit" button.
- Clicking "Edit" MUST open a form pre-filled with the current configuration.
- The form MUST allow updating: base URL, API key, models.
- The provider name MUST NOT be editable (used as identifier).
- On submit, the form MUST send `PUT /v1/providers/{name}` with the updated configuration.
- On success, the provider list MUST refresh.

#### Scenario: Edit provider
- **WHEN** a user clicks "Edit" on a provider and modifies the base URL
- **THEN** the provider is updated and the list refreshes

#### Scenario: Edit preserves name
- **WHEN** a user edits a provider
- **THEN** the name field is read-only

### Requirement: Remove provider
- Each provider entry MUST include a "Remove" button.
- Clicking "Remove" MUST show a confirmation dialog.
- On confirmation, the form MUST send `DELETE /v1/providers/{name}`.
- On success, the provider is removed from the list.

#### Scenario: Remove provider
- **WHEN** a user clicks "Remove" and confirms
- **THEN** the provider is deleted and no longer appears in the list

#### Scenario: Cancel remove
- **WHEN** a user clicks "Remove" but cancels the confirmation
- **THEN** no action is taken

### Requirement: Provider health check
- Each provider entry MUST include a "Check Health" button.
- Clicking "Check Health" MUST send `POST /v1/providers/{name}/health`.
- The button MUST show a loading state during the check.
- On completion, the provider status MUST update to reflect the result (healthy/unhealthy).

#### Scenario: Health check passes
- **WHEN** a user clicks "Check Health" and the provider responds
- **THEN** the status updates to "Healthy" with a green indicator

#### Scenario: Health check fails
- **WHEN** a user clicks "Check Health" and the provider is unreachable
- **THEN** the status updates to "Unhealthy" with a red indicator

### Requirement: Provider enable/disable toggle
- Each provider entry MUST include an enable/disable toggle.
- The toggle MUST send `PUT /v1/providers/{name}` with `enabled: false` to disable.
- Disabled providers MUST NOT be used for routing but remain configured.
- The toggle MUST reflect the current state on load.

#### Scenario: Disable provider
- **WHEN** a user toggles a provider to disabled
- **THEN** the provider is marked disabled and excluded from routing

#### Scenario: Enable provider
- **WHEN** a user toggles a disabled provider to enabled
- **THEN** the provider is marked enabled and included in routing
