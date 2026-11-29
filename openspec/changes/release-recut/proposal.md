## Why

The session on 2026-11-29 fixed three release-blocking defects (router construction panic, `${VAR}`-in-comment startup abort, single-asset release collision) and corrected 13 documentation claims, all landed on `main` as `3ed070d` and `9ed8103`. Two loose ends remain that would otherwise exist only in conversation history:

1. **The `v0.1.0` release was cut before the asset-naming fix landed.** Its pipeline (`run 46251405644`) was cancelled mid-docker-leg; the release itself still exists with one mis-named `gateway-api` asset (macOS-only, collapsed by `download-artifact`'s `merge-multiple`) instead of the four platform binaries the corrected `release.yml` now produces. The tag must be moved to `9ed8103` and the release re-cut.
2. **Two follow-ups were deliberately scoped out of today's commits**: one unflagged docs claim (the `architecture.mdx` design table carries the same unverifiable latency claim the index card had), and a process guard so the accumulated openspec debt (8 unarchived changes, some at 0/18 tasks) cannot recur silently.

## What Changes

- **Recut `v0.1.0`**: delete the 1-asset release and its tag (zero downloads recorded), re-tag at `9ed8103`, let the corrected pipeline publish four correctly-named binaries plus the GHCR image, then verify every platform/download claim the docs make.
- **Docs**: soften the design-table row in `architecture.mdx` — keep structural facts (memory safety, no GC pauses), drop or evidence the latency claim.
- **Process guard**: a `ci.yml` step that surfaces unarchived openspec changes and unchecked task counts in the job summary, plus triage of the existing 8-change backlog so the signal starts from clean debt.

## Capabilities

### New Capabilities
_None._

### Modified Capabilities
_None._ Operational re-cut, one documentation correction, and a CI reporting step; no runtime behavior changes.

## Impact

- GitHub: release `v0.1.0` deleted and re-created from a different commit (downloads so far: zero); tag `v0.1.0` moves to `9ed8103`.
- Docs: one table row in `docs-site/src/content/docs/architecture.mdx` (site rebuilds via `docs.yml`).
- Workflows: one non-blocking reporting step in `ci.yml`.
- Risk: none to source history — only a tag moves; the original pipeline is already cancelled so there is no concurrent publisher.
