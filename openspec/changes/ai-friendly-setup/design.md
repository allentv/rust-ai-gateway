## Context

The distribution surface is two public WIP repos: `tributary-gateway/tributary` (README quick start, binary releases, examples) and `tributary-gateway/docs` (Starlight docs site). The private source repo is NOT a customer surface — yet `docs-site/.../getting-started.mdx` currently tells customers to clone `github.com/allentv/tributary-gateway` (the private repo). Launch is binary/docs-only, so docs are the onboarding. Harnesses converge on reading procedural markdown and verifying output; `gateway-cli config validate <path>` and `/health` `/ready` endpoints are the existing self-check mechanism (`gateway-cli` CLI: `config`, `status`, `cache` subcommands). The repo also ships a `mock-provider` crate with Dockerfile enabling key-free pipeline verification.

## Goals / Non-Goals

**Goals:**
- One canonical, harness-agnostic setup guide (`SETUP.md`) in the distribution repo.
- A thin skill package (`SKILL.md` + `verify.sh`) for skill-aware harnesses, referencing — not duplicating — SETUP.md.
- Pointer files (`AGENTS.md`, `.cursorrules`, `.github/copilot-instructions.md`) routing every harness convention to the same guide.
- Fix the private-repo clone step in docs-site getting-started.
- Deterministic key-free verification path via mock-provider documented.

**Non-Goals:**
- No production-code changes in the private repo — no new CLI commands, no config schema changes (the guide works with today's surface).
- No CI for the distribution repos (docs-only; landing incrementally in WIP repos).
- No skill registry publishing; skills ship as a folder in the distribution repo.
- No per-harness duplicated guides (single-source discipline applies to skills too).

## Decisions

### D1: SETUP.md is the single source of truth; everything else points at it
Guide lives at `tributary/SETUP.md`. Pointer files, the skill body, docs-site links all reference it. No content copy anywhere.
- **Why**: drift between duplicated guides is the failure mode that makes AI onboarding unreliable; one canonical file + pointers is the discipline that keeps a harness's steer accurate.
- **Alternative considered**: separate per-harness guides. Rejected — content forks, fixes don't propagate.

### D2: Skill = frontmatter + reference + bundled verify.sh
`skills/ai-gateway-setup/SKILL.md` has `name: ai-gateway-setup` and a `description` phrased for intent matching ("Set up and verify the AI gateway…"), a body that instructs "read SETUP.md at <repo link> and follow it," and `scripts/verify.sh` (idempotent: curl `/health`, curl `/ready`, one `POST /v1/chat/completions`; exit non-zero on any failure).
- **Why**: discovery (skill-aware harnesses auto-load on setup intent) + a real executable gate without step duplication. The script is the same verification the guide's last section describes — the skill gives it a file the agent can run and check the exit code.
- **Alternative considered**: skill body duplicates the steps → rejected (D1). Bundle no script → rejected (the executable gate is the skill's added value).

### D3: Pointer files are one-line references
`AGENTS.md`, `.cursorrules`, `.github/copilot-instructions.md` each contain only: "This repo's setup procedure: see SETUP.md. Follow it if asked to install/configure the gateway." No guide content.
- **Why**: harnesses auto-load different convention files; pointers avoid drift. Matches the skill decision.

### D4: Getting-started fix routes through real distribution paths
docs-site `getting-started.mdx` step 1 changes from `git clone github.com/allentv/tributary-gateway` to the binary download (`curl -L …/releases/latest/…/tributary-linux-amd64`) or `docker pull ghcr.io/tributary-gateway/tributary`, matching tributary README. `.env`/config steps adapt to the binary config layout (config dir + `--config` flag), not repo-relative `.env.example`.
- **Why**: the guide must be executable by the customer's actual surface; a private-repo clone fails for customers and their agents alike.

### D5: Key-free path via existing mock-provider, documented not built
The guide documents running mock-provider (existing Dockerfile) and pointing the gateway's bench-style config at it, verifying a chat round-trip before real keys. No new mock code.
- **Why**: deterministic, no secrets needed; reuses the bench pattern already proven in `docker-compose.bench.yml`.

## Risks / Trade-offs

- [Skill discovery only in skill-aware harnesses] → Accepted asymmetry: AGENTS.md/SETUP.md remain the universal path; the skill is additive, not required.
- [Docs-site getting-started currently exercises the private repo's docker-compose + redis topology] → The fix changes the install path; redis/cache section stays but is scoped to optional cache behavior; config steps reference the standalone binary flow.
- [verify.sh depends on provider reachability for /ready] → Document that the key-free/mock path is the recommended default verification; real-key `/ready` requires live network to providers.
- [Distribution repos are WIP with no CI] → Pointer-file drift guarded by single-source discipline (D1/D3), not tooling; a future docs lint could validate SETUP.md steps, deferred.
- [SETUP.md itself may contain commands that drift from the binary's behavior] → Guide is written against `gateway-cli` subcommands and endpoints already covered by existing tests; any behavior change must update the guide at the same commit (documented convention in the repo README).

## Migration Plan

1. Land `SETUP.md` in tributary repo (single PR, WIP-safe); link from tributary README.
2. Add skill package + pointer files in the same area of the repo.
3. Fix docs-site getting-started.mdx; add "AI-assisted setup" link to SETUP.md.
4. Verify by running the guide's steps manually on a clean machine (or with an actual harness in a partner session) — the end-state check is the accept test.
5. No rollback concerns (docs-only additive); reverting any PR restores prior state.

## Open Questions

- None that change specs/approach. (Whether to also publish the skill to a community skill registry, and whether a future docs lint validates SETUP.md commands, are tracked separately.)