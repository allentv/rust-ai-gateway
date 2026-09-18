# Launch Tracker — Hard Dependencies

**Target**: Public launch (binary/docs-only repo, no source)
**Deadline**: End of November 2026
**Budget**: ~85hr across 10 weeks (12hr/week)
**Created**: 2026-09-18

---

## Status Legend

- `[ ]` Not started
- `[-]` In progress
- `[x]` Done
- `[!]` Blocked

---

## Phase 1: Infra — Private Repo (Weeks 1-2)

- [x] Docker multi-stage build + Compose (gateway + Redis)
- [x] Amazon Linux 2023 Dockerfile (`Dockerfile.amazonlinux`)
- [x] Fix release workflow: multi-platform Docker builds (linux/amd64, linux/arm64)
- [x] Fix release workflow: multi-platform binary releases (linux/amd64, linux/arm64, macOS)
- [ ] Publish to private repo's GHCR + GitHub Release (cross-repo to public deferred to Phase 5)

**Done condition:** `docker build` produces minimal image; `v0.1.0` tag on private repo produces GitHub Release with multi-platform binaries + Docker images in private GHCR.

---

## Phase 2: Benchmarks (Weeks 3-4)

- [x] Mock provider (configurable latency/failure) — already existed, added Dockerfile
- [x] Streaming latency benchmark (`bench/bench-streaming.sh`)
- [x] Throughput benchmark (`bench/bench-throughput.sh`)
- [x] Memory footprint benchmark (`bench/bench-memory.sh`)
- [x] Cold start benchmark (`bench/bench-startup.sh`)
- [x] Benchmark stack (`docker-compose.bench.yml` + `bench/run-all.sh`)
- [ ] Competitive comparison vs LiteLLM — **deferred to post-launch**

**Done condition:** `bench/` directory with reproducible scripts; benchmark stack runs end-to-end.

---

## Phase 3: Docs (Weeks 5-6)

- [x] Starlight docs site (`docs-site/`)
- [x] Landing page (Introduction)
- [x] Quick Start guide (5-min docker quickstart)
- [x] Configuration reference (all schema options)
- [x] API Reference (endpoints, request/response shapes)
- [x] Architecture overview (request flow, design decisions)
- [x] Benchmarks docs (how to run, interpretation)
- [x] Deployment guide (Docker, binary, Kubernetes)
- [ ] README rewrite (deferred — docs site covers this)

**Done condition:** Docs site builds and serves; covers all implemented features.

---

## Phase 4: Brand + Landing (Weeks 7-8)

- [ ] Finalize project name + register domain + create GitHub org
- [ ] Landing page (single-page: value prop, benchmark highlights, CTA)
- [ ] Blog: "Why I built a Rust AI Gateway" (launch post)

**Done condition:** Landing page live on Cloudflare Pages/Vercel; blog post drafted and reviewed by design partners.

---

## Phase 5: Partners + Launch (Weeks 9-11)

- [ ] Recruit 3-5 design partners (companies using 2+ AI providers)
- [ ] Onboarding guide for design partners
- [ ] Create public repo (docs, examples, issue templates, no source code)
- [ ] Set up cross-repo publishing (private CI → public repo's GHCR + releases)
- [ ] Prep HN/Reddit/Twitter content
- [ ] Launch week execution (HN, r/rust, r/programming, Twitter thread)

**Done condition:** Public repo live with docs + release links; 3-5 partners with onboarding complete; launch content published; all issues responded to within 24hr.

---

## Notes

- Active OpenSpec changes (`integration-tests`, `config-hot-reload`, `telemetry-metrics`, `rate-limit-per-key`) are paused — not on critical path for binary/docs-only launch.
- Enterprise features (`enterprise-gateway`) are post-launch per strategy.
- Review weekly; update status after each session.
