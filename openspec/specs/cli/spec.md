# CLI

## Purpose
Provide a command-line tool for validating and inspecting gateway configuration and managing the gateway.

## Requirements

### Requirement: Config validation command
- The CLI MUST provide `config validate <path>` validating a config file via `gateway_config::validation::load_config_with_env()`.
- The CLI MUST provide `config show <path>` displaying the parsed configuration as JSON.

#### Scenario: Validate a config file
- **WHEN** `config validate` runs on a valid config file
- **THEN** validation succeeds and reports success

#### Scenario: Show config as JSON
- **WHEN** `config show` runs on a config file
- **THEN** the parsed configuration is printed as JSON

### Requirement: Status command
- The CLI MUST provide `status` displaying configured providers, models, and server info from config.

#### Scenario: Show status
- **WHEN** `status` runs
- **THEN** providers, models, and server info are displayed from config

### Requirement: Cache command
- The CLI MUST provide `cache clear` and `cache stats` subcommands (placeholder until caching is wired as middleware).

#### Scenario: Cache subcommands present
- **WHEN** the CLI cache command is invoked
- **THEN** `clear` and `stats` subcommands are available

#### Scenario: CLI parses subcommands
- **WHEN** the binary is invoked with a subcommand (config, status, or cache)
- **THEN** the clap parser dispatches to the matching command handler