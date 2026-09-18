# Naming Decision — Tributary

**Date**: 2026-09-18
**Status**: Decided (domain available)

---

## Decision

**Project name**: Tributary
**Domain**: Deferred — will use GitHub Pages until launch trajectory is clear. `tributaryproxy.com` available on GoDaddy as backup.
**GitHub org**: [github.com/tributary-gateway](https://github.com/tributary-gateway)
**CLI binary**: `tributary`
**Tagline direction**: "The river that feeds your AI" / "Route everything. Lose nothing."

---

## Repository Structure

| Repo | GitHub | Local Path | Visibility | Purpose |
|---|---|---|---|---|
| `rust-ai-gateway` | `github.com/allentv/rust-ai-gateway` | `~/workspace/github/rust-ai-gateway` | Private | Source code, CI/CD |
| `tributary` | `github.com/tributary-gateway/tributary` | `~/workspace/github/tributary-gateway/tributary` | Public | README, binary releases, issue templates, examples — no source |
| `docs` | `github.com/tributary-gateway/docs` | `~/workspace/github/tributary-gateway/docs` | Public | Documentation site (Starlight) |
| `website` | `github.com/tributary-gateway/website` | `~/workspace/github/tributary-gateway/website` | Public | Landing page, blog |

The public `tributary` repo is the distribution point. Users download binaries, file issues, and find examples. Source code stays in the private repo. CI builds binaries and pushes them as GitHub Releases on the public repo.

---

## Why "Tributary"

A tributary is a river that flows into a larger river. The metaphor maps directly to what this project does: requests flow from multiple sources through a single gateway to their destination.

### Recallability

Tributary is a common English word taught in school geography. First exposure isn't learning — it's recognition. Recognition is the strongest memory hook. One mention, people nod. They already know what it means.

- **Distinctive phonemes.** The "trib-" onset is punchy and uncommon in product names.
- **Visual imagery.** Rivers converging. Mental pictures stick; abstract words don't.
- **Casual shortening.** "Trib-try" in speech — a sign of memorability.
- **Unambiguous spelling.** Hear it once, spell it correctly.

### Domain & Namespace

- `tributary.dev` — short, modern, fits the project
- `tributary` as GitHub org/repo name — clean, no collision in the AI gateway space
- `tributary` as CLI — `tributary serve`, `tributary config`, `tributary bench`

---

## Alternatives Considered

| Name | Verdict | Reason |
|---|---|---|
| Cairn | Taken | `cairn-rs` is an AI agent control plane on GitHub |
| Strata | Taken | Strata Identity's "AI Identity Gateway" — direct name collision |
| Arc | Taken | `archgw` — 4.4k star AI gateway. "Arc" in this space = them |
| Axiom | Taken | `axiomstudio.ai/llm-gateway` — an LLM gateway product |
| Flume | Taken | LinkedIn's Flume is well-known in data engineering |
| Kalos | Taken | `kalos` — AI coding agent orchestrator on GitHub |
| Luminal | Clear but rejected | Sounds like a pharmaceutical (phenobarbital brand name). Medical confusion |
| Portage | Clear but rejected | "Port" dominates the mental namespace in tech. Blurs with networking terms |
| Nunctus | Clear but rejected | Invented word, no recognition anchor. Requires building memory from scratch |
| Ferrous | Crowded | `ferrum-ai-gateway`, `ferro-labs/ai-gateway` — the "ferrous" namespace is busy |
| Kiln | Adjacent | `kiln.tech` exists as an AI model comparison tool. Confusion risk |

---

## Naming Criteria (for reference)

When evaluating project names, prioritize in this order:

1. **Recallability** — Does the target audience already know this word? Recognition > invention.
2. **Distinctiveness** — Phonetically unique in the product's category. No confusion with existing tools.
3. **Metaphor fit** — Does the word's meaning map to what the product does?
4. **Namespace availability** — GitHub org, .dev/.com domain, CLI binary name, crates.io package.
5. **Spelling** — Unambiguous from audio. No "is it K or C?" moments.
6. **Enterprise tone** — Serious enough for B2B adoption, not toy-like.
