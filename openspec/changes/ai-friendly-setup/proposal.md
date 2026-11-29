## Why

Customers increasingly set up self-hosted software with an AI coding harness (Claude Code, Cursor, Copilot, Codex) guiding the process — reading docs, running commands, verifying output. Today no customer-facing artifact is structured for that: the tributary README is prose, and the docs-site getting-started guide contains a broken step linking customers to the **private** source repo (`github.com/allentv/tributary-gateway`), which no customer or agent can clone. Launch is binary/docs-only, so the docs surface *is* the onboarding surface.

## What Changes

- **New `ai-assisted-setup` capability**: the project ships an agent-optimized setup guide that AI coding harnesses can follow autonomously to provision, configure, and verify the gateway.
- **`SETUP.md`** (canonical, harness-agnostic) in the tributary distribution repo: header/purpose, checkable prerequisites, verb-first numbered steps each with exact command + quoted expected output, `gateway-cli config validate` loops for agent self-correction, end-state verification (`/health`, `/ready`, one chat round-trip), symptom→cause→fix table, and safety rails for autonomous agents.
- **Thin per-harness pointer files** (`AGENTS.md`, `.cursorrules`, `.github/copilot-instructions.md`) in the distribution repo, each referencing `SETUP.md` only, to avoid content drift across harness conventions.
- **Agent Skills package** (`skills/ai-gateway-setup/`) in the distribution repo: `SKILL.md` with frontmatter (name + description for skill-aware harness auto-discovery) whose body references `SETUP.md` as the canonical guide, plus a bundled `scripts/verify.sh` providing an idempotent end-state check (`/health`, `/ready`, one chat round-trip) with a pass/fail exit code. SETUP.md remains the single content source; the skill adds discovery and a real verification command without duplicating steps.
- **Fix the broken getting-started link**: docs-site `getting-started.mdx` step 1 must stop cloning the private repo; the guide routes through the binary download or GHCR image (the real distribution paths), matching the tributary README quick start.
- **Cross-link** `SETUP.md` from docs-site and both READMEs.
- **Deterministic verification path** (optional but recommended): document using the existing `mock-provider` crate so the guide can verify the full gateway pipeline key-free before real keys are added.
- **BREAKING**: none — additive docs/distribution work, no production-code changes.

## Capabilities

### New Capabilities

- `ai-assisted-setup`: the distribution ships an agent-readable setup guide (`SETUP.md`), an Agent Skills package (`SKILL.md` + `verify.sh`) for skill-aware harnesses, harness pointer files, and corrected onboarding links so any AI coding harness can guide a customer through install, configuration, and verification.

### Modified Capabilities

_None._ (The docs-site fix and README links are distribution-surface changes; the `production-readiness` documentation requirement already requires README/docs presence, which stays true.)

## Impact

- Distribution repos: `tributary-gateway/tributary` (new `SETUP.md` + pointer files, README link) and `tributary-gateway/docs` (getting-started fix, SETUP.md link). Both are public, WIP repos — safe to land incrementally.
- Private repo: no code changes; only OpenSpec change artifacts live here.
- No runtime, config, or API surface changes. No new dependencies. No CI changes required (docs-only); optional future lint could validate SETUP.md step commands, deferred.