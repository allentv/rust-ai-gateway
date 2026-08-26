## MODIFIED Requirements

### Requirement: Config hot-reload
- The gateway MUST watch the active config file and reload it when it changes.
- The reloaded config MUST be re-validated before applying; an invalid reloaded config MUST be rejected, leaving the previous config active and logging the failure.
- Runtime state derived from config (rate limiters, cache, auth keys, routing) MUST be rebuilt from the applied reload.

#### Scenario: Config file changed
- **WHEN** the active config file is modified and the new content is valid
- **THEN** the gateway applies the new config and its derived runtime state without restarting

#### Scenario: Invalid reloaded config rejected
- **WHEN** the active config file is modified and the new content fails validation
- **THEN** the gateway keeps the previous config and reports the validation failure