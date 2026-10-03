# Enterprise Features Phase 1 Spec Sync — Tasks

## 1. Delta authoring

- [x] 1.1 Author MODIFIED deltas (SSO/OIDC, group mapping, attributes, GBAC, virtual keys, RBAC, audit, provider management, alerting, team management) with all original scenarios carried; verify `openspec validate enterprise-features-sync` passes
- [x] 1.2 Author ADDED deltas (SSO login endpoints, virtual key management API, role assignment API) grounded in shipped router/handler contracts; verify each requirement has scenarios and validate passes

## 2. Consistency verification

- [x] 2.1 Cross-check every shipped claim in the delta against code (route table in router.rs, 429 body types in rate_limit.rs, audit filter params in handlers/audit.rs, registry error mapping in handlers/providers.rs, role endpoint in handlers/users.rs); verify each claim cites matching implementation behavior
- [x] 2.2 Confirm pending items are accurately scoped (GBAC core-only, team CRUD absent, per-key team scoping absent) by grepping for enforcement points; verify no request-path gbac_check call and no teams handler exist
- [x] 2.3 Run `openspec validate enterprise-features-sync` and `openspec status --change enterprise-features-sync` after any edits; verify 4/4 artifacts and valid deltas

## 3. Landing

- [ ] 3.1 Commit the change directory on `feat/enterprise-phase1` and push to PR #23; verify the PR diff shows only openspec artifacts
- [x] 3.2 Record follow-ups (GBAC request-path enforcement, teams API) as notes in the change proposal for future sessions; verify the follow-ups are listed in proposal.md
