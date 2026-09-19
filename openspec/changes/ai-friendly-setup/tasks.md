## 1. Canonical SETUP.md

- [ ] 1.1 Author `SETUP.md` in the tributary distribution repo: purpose header, prerequisites with check commands, verb-first steps with exact commands + quoted expected output, `gateway-cli config validate` loops, troubleshooting table, safety rails; verify each step's commands actually run against the released binary
- [ ] 1.2 Write end-state verification section (health, ready, one chat round-trip) and verify all three succeed manually on a clean machine
- [ ] 1.3 Add SETUP.md link to tributary README and docs-site; verify links resolve

## 2. Skill Package

- [ ] 2.1 Create `skills/ai-gateway-setup/SKILL.md` with frontmatter (name `ai-gateway-setup`, intent-matching description) and body referencing SETUP.md as canonical; verify the skill installs/loads in a skill-aware harness
- [ ] 2.2 Create `skills/ai-gateway-setup/scripts/verify.sh` (idempotent: /health, /ready, one chat round-trip; non-zero exit on failure); verify it exits 0 against a running gateway and non-zero when gateway is down

## 3. Pointer Files

- [ ] 3.1 Add `AGENTS.md`, `.cursorrules`, `.github/copilot-instructions.md` in tributary repo, each containing only a reference to SETUP.md; verify no guide content is duplicated

## 4. Docs Fixes

- [ ] 4.1 Fix docs-site getting-started.mdx step 1: replace private-repo clone with binary download or GHCR image; verify no private/`allentv` references remain anywhere in onboarding
- [ ] 4.2 Adapt config steps in getting-started to the binary config layout (`--config` flag + config dir); verify the steps run against the released binary
- [ ] 4.3 Add optional key-free verification path (mock-provider) to the guide; verify a chat round-trip succeeds against mock-provider with no real keys

## 5. Validation

- [ ] 5.1 Run the guide end-to-end on a clean machine with a real harness (or documented manual equivalent) and confirm the end-state checks pass
- [ ] 5.2 Confirm no production-code changes were made in the private repo (grep diff scope) and open OpenSpec change planning is complete
- [ ] 5.3 Note in tributary README that SETUP.md must be updated in the same commit as any binary/CLI behavior change