# Design — Enterprise Features Phase 1 Spec Sync

## Context

`specs/enterprise-features/spec.md` predates implementation (2026-08-14); Phase 1 shipped under `skip_specs: true` and archived 2026-10-03 with 900 green tests. This change reconciles spec text with shipped behavior. Delta rules enforced by `openspec validate`: MODIFIED requirements replace the whole block and must carry every existing scenario; genuine removals need REMOVED+ADDED operations.

## Goals / Non-Goals

**Goals:**
- Every MODIFIED/ADDED requirement is checkable against the Phase 1 test suite or documented behavior
- Shipped-vs-pending splits named explicitly (GBAC enforcement, team CRUD) rather than silently aspirational

**Non-Goals:**
- Rewriting aspirational sections that no code claims (e.g. Compliance Support)
- Code changes, endpoint changes, or new behavior — spec text only
- Merging with `playground-ui`/`web-ui` deltas (different capabilities, no interaction)

## Decisions

### 1. IdP integration restated as standards-based interop
Original: "MUST integrate with Okta, Azure AD, Keycloak, Google Workspace" — unfalsifiable without live IdP tests (deferred at archive). New text requires standards compliance (discovery/JWKS/signature/audience/conditions) such that compliant IdPs work, with live per-IdP validation explicitly out of band. *Alternative*: keep the original and fail the requirement — rejected: the shipped offline suite (fixture-signed tokens, full validation matrix) genuinely satisfies protocol-level integration.

### 2. GBAC and team CRUD kept as requirements with "pending/deferred" bullets
Both are spec-required, core-only (GBAC) or absent (team CRUD). *Alternative*: REMOVED the requirements — rejected: they remain the target contract, and REMOVED would lose them from the source of truth. Naming the gap inside the requirement keeps the spec honest and the follow-up work visible. Follow-ups: GBAC request-path enforcement (wire `gbac_check` into the chat flow) and a teams API change.

### 3. Team-lead key scoping clarified, not weakened
Original "team leads MUST manage their team's virtual keys" implied per-key restriction; shipped claims carry no team, so enforcement is route-level. Text states route-level as shipped semantics and names per-key restriction as unenforced. *Alternative*: omit — rejected: silence would re-introduce the mismatch this change exists to fix.

### 4. Audit store backends corrected to shipped set
Original listed PostgreSQL/ClickHouse/S3; shipped DDL exists on SQLite/PostgreSQL/MySQL (audit_logs on all three). ClickHouse/S3 removed from the MUST list; web-UI querying delegated to the web UI capability (delta exists in `enterprise-web-ui`).

### 5. New ADDED requirements are endpoint-shaped on purpose
SSO login endpoints, key management API, and role assignment API are externally observable HTTP contracts tests already cover; endpoint names/semantics in spec text match the shipped handlers exactly (verified against router.rs and handler signatures during Phase 1 integration).

## Risks / Trade-offs

- [Spec drift recurs if future changes ship under skip_specs again] → This change establishes the pattern: archive-time reconciliation with a dedicated sync change; note carried in the change's tasks.
- ["Pending" bullets linger indefinitely] → Both pending items (GBAC enforcement, team CRUD) are named in the proposal's follow-ups; each needs its own change to clear.
- [MODIFIED blocks restate large original text] → Required by delta semantics (whole-block replacement); scenarios carried verbatim where behavior unchanged.

## Migration Plan

Not applicable — spec-only change; main spec merges at archive via delta sync. No deployment impact.

## Open Questions

- None blocking. Deferred decisions (GBAC enforcement wiring point, team API shape) belong to their own future changes.
