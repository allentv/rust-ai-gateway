## 1. Cancel Old Pipeline

- [x] 1.1 Cancel release run `46251405644` (submitted 2026-11-29; concluded `cancelled`)

## 2. Recut v0.1.0

- [ ] 2.1 Confirm no release workflow run is active (`gh run list --workflow=release.yml`) before touching the tag
- [ ] 2.2 Delete release and tag: `gh release delete v0.1.0 --cleanup-tag -y` (zero downloads recorded; repo history untouched)
- [ ] 2.3 Re-tag `v0.1.0` at `9ed8103` (contains the per-platform rename fix from `3ed070d`) and push
- [ ] 2.4 Watch the new release run to green (binaries → assets → docker legs)
- [ ] 2.5 Verify exactly four platform assets plus checksums: `gateway-api-linux-amd64`, `gateway-api-linux-arm64`, `gateway-api-macos-amd64`, `gateway-api-macos-arm64`
- [ ] 2.6 Verify GHCR tags republished (`latest` + version) and a fresh `docker pull` serves the image
- [ ] 2.7 Cross-check every platform/download claim in `README.md`, `docs-site/.../deployment.mdx`, `getting-started.mdx`, and `benchmarks.mdx` against the actual asset list

## 3. Leftover Docs Claim

- [ ] 3.1 Soften the design-table row in `docs-site/src/content/docs/architecture.mdx` ("Sub-millisecond overhead, memory safety, no GC pauses"): keep structural facts, drop the latency claim unless a benchmark backs it; rebuild docs

## 4. Openspec Debt Guard

- [ ] 4.1 Add a non-blocking `ci.yml` step that writes unarchived `openspec list` changes and their unchecked task counts into the job summary, so debt is visible on every PR
- [ ] 4.2 Triage the 8 existing unarchived changes (`integration-tests` 0/18, `user-acceptance-testing` 0/18, `ai-friendly-setup` 0/12, `enterprise-web-ui` 0/22, `k8s-helm-chart` 0/19, `non-k8s-deployments` 0/13, `playground-ui-enhancements` 21/49, `e2e-release-gate` 2/16): archive the obsolete, fold the valuable into active changes — so task 4.1 starts from clean debt
- [ ] 4.3 Refresh the stale `openspec/config.yaml` context (edition, test counts, test convention) so scaffolding matches the repo
