## Purpose

Defines how the gateway's distribution onboarding is consumed by AI coding harnesses: an agent-optimized setup guide and pointer files that let any harness guide customers through install, configuration, and verification, plus corrected onboarding links so the documented paths are real and cloneable.

## ADDED Requirements

### Requirement: Agent-readable setup guide
- The distribution MUST ship a canonical setup guide (`SETUP.md`) written so an AI coding harness can follow it step by step without human mediation.
- The guide MUST structure every step as a verb-first instruction with the exact command to run and the expected output quoted, so an agent can compare observed output against expectation and self-correct.
- The guide MUST open with a purpose/scope header and a prerequisites section where each prerequisite has a check command.
- The guide MUST end with an end-state verification section: `/health` responds 200, `/ready` reaches providers, and one chat round-trip succeeds.

#### Scenario: Agent completes setup from guide alone
- **WHEN** an AI coding harness follows `SETUP.md` from a clean machine with a provider key available
- **THEN** the gateway is installed, configured, and verified — `/health` 200, `/ready` green, one chat round-trip succeeds — without human direction

#### Scenario: Agent self-corrects on config error
- **WHEN** a step's config validation fails
- **THEN** the agent can read the failure, fix the config, and re-run validation to reach the expected output

### Requirement: Config validation checkpoint commands
- The guide MUST use `gateway-cli config validate <path>` as the checkpoint for configuration steps and document its expected pass output.
- The guide MUST route sensitive values through `${ENV_VAR}` substitution and instruct the agent to set them via platform env or secrets mechanisms, never to embed real keys in the guide or config file verbatim.

#### Scenario: Validation gate blocks bad config
- **WHEN** the agent runs `gateway-cli config validate` on the configured file
- **THEN** the gateway configs are validated and the expected output is shown before continuing to the next step

### Requirement: Harness pointer files
- The distribution MUST ship thin pointer files for the major harness conventions (`AGENTS.md`, `.cursorrules`, `.github/copilot-instructions.md`), each containing only a reference to `SETUP.md`, so harnesses that auto-discover their own convention file route to the single canonical guide.
- Pointer files MUST NOT duplicate guide content, to avoid drift.

#### Scenario: Harness discovers its convention file
- **WHEN** a harness that auto-loads `AGENTS.md` (or its own convention file) is pointed at the distribution repo
- **THEN** it reads the pointer and follows the single `SETUP.md` guide

### Requirement: Agent Skills package
- The distribution MUST ship an Agent Skills package (`skills/ai-gateway-setup/SKILL.md`) with frontmatter `name` and `description` written so skill-aware harnesses auto-discover it from setup intent.
- The skill body MUST reference `SETUP.md` as the canonical guide and MUST NOT duplicate its steps, to avoid content drift.
- The skill MUST bundle a `verify.sh` script providing an idempotent end-state check — `/health` 200, `/ready` green, one chat round-trip — that exits non-zero when the gateway is not fully set up.

#### Scenario: Skill auto-discovered from intent
- **WHEN** a skill-aware harness is asked to set up the gateway in an environment where the skill is installed
- **THEN** the harness loads the skill by its description and follows its reference to `SETUP.md`

#### Scenario: Verification script gates completion
- **WHEN** the agent runs the bundled `verify.sh` after setup
- **THEN** it exits 0 only when `/health`, `/ready`, and a chat round-trip all succeed, and non-zero otherwise

### Requirement: Corrected onboarding links
- All customer-facing onboarding (docs-site getting-started, READMEs) MUST reference only authentic distribution paths: the released binary download or the published GHCR image.
- NO onboarding document MAY instruct cloning a private or non-existent repository.

#### Scenario: Getting-started uses distribution paths only
- **WHEN** a customer (or a harness) follows the docs-site getting-started guide
- **THEN** every download/install step uses the binary release or GHCR image, never a private source-repo clone

### Requirement: Optional key-free verification path
- The guide MUST document an optional deterministic verification path using the provided mock provider so the full gateway pipeline (routing → provider → response) can be proven without real provider keys, before the user swaps in production keys.

#### Scenario: Key-free pipeline verification
- **WHEN** the user runs the mock-provider verification path with no real API keys set
- **THEN** a chat round-trip through the gateway succeeds against the mock provider, proving the pipeline works