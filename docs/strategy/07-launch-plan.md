# Launch Plan — Rust AI Gateway

**Timeline**: 2 months to public launch (November 2026)
**Goal**: Ship production-quality gateway with documentation + binaries; source remains private until month 9+

---

## Strategy: Private Source, Public Documentation

**Phase 1 (Months 0-9)**: Private source code. Public GitHub repo with:
- Documentation (onboarding, deployment, configuration)
- Pre-built binaries and Docker images
- Issue tracker and discussions for community support
- No source code — rapid iteration without public scrutiny

**Phase 2 (Month 9+)**: Open-source launch. Drop the source code as a second launch event:
- Blog post: "We're open-sourcing the AI gateway"
- HN/Reddit/Twitter blast
- Community can now contribute
- Enterprise features remain BSL

### Why This Works

| Benefit | Why It Matters |
|---------|----------------|
| Rapid iteration | No public code review during critical early phase |
| No license complexity | BSL, MIT, whatever — doesn't matter yet |
| Enterprise trust | "Private source" = "we vetted this carefully" |
| Clean open-source launch | Month 9+ you drop the source with fanfare |
| Community building | Issues, discussions, docs = engagement without code |
| No half-baked reviews | HN won't roast "incomplete" code |

### What Goes in the Public Repo

**DO include**:
- README (problem → solution → quickstart → benchmarks)
- docs/ (deployment, configuration, API reference)
- releases/ (pre-built binaries, Docker images)
- examples/ (sample configs, use cases)
- Issue templates (bug report, feature request)
- Discussion forum

**DON'T include**:
- Source code (yet)
- Cargo.toml / go.mod (people will try to build)
- CI workflows (reveals architecture)

---

## Current State Assessment

### What Exists (Good)
- Core routing engine with OpenAI + Anthropic providers
- Rate limiting, cost metering, response caching middleware
- Configuration system with YAML/TOML support
- Basic API (chat completions, health, readiness)
- OpenSpec specs for 16 capabilities
- Strategy docs (thesis, monetization, go-to-market)
- CI pipeline + benchmark harness skeleton

### What's Missing for Launch
- No Docker image published
- No landing page / brand identity
- No benchmarks with real numbers
- No design partners recruited
- No blog content written
- No SEO foundation
- Enterprise features (SSO, RBAC, audit) are spec-only
- Web UI is spec-only

### Hard Constraints
- 12hr/week time budget
- Solo maintainer
- Current employer conflict-of-interest risk
- 2-month timeline

---

## Part 1: Software Infrastructure Setup

### Week 1-2: Production Readiness

| Task | Effort | Priority | Why |
|------|--------|----------|-----|
| Docker multi-stage build | 2hr | P0 | Users expect `docker run` in 5 minutes |
| Docker Compose stack (gateway + Redis) | 2hr | P0 | Local dev experience |
| Helm chart for K8s | 4hr | P1 | Enterprise adoption prerequisite |
| GitHub Actions release workflow | 3hr | P0 | Automated binary + Docker image on tag |
| Binary releases (Linux amd64/arm64, macOS) | 2hr | P0 | Users shouldn't compile |
| GHCR + Docker Hub publishing | 1hr | P0 | Distribution channels |

**Deliverables**:
- `docker pull ghcr.io/<org>/ai-gateway:latest` works
- `v0.1.0` tag produces GitHub Release with binaries + Docker image
- Helm chart in `charts/` directory

### Week 2-3: Benchmarking Suite

| Task | Effort | Priority | Why |
|------|--------|----------|-----|
| Mock provider (configurable latency/failure) | 4hr | P0 | Reproducible benchmarks |
| Streaming latency benchmark | 4hr | P0 | Core performance claim |
| Throughput benchmark (wrk/oha) | 3hr | P0 | "10k concurrent streams" claim |
| Memory footprint benchmark | 2hr | P0 | "10x less memory than Python" |
| Competitive comparison (vs LiteLLM) | 4hr | P0 | Marketing ammunition |
| Benchmark CI (PR comments) | 2hr | P1 | Catch regressions |

**Deliverables**:
- Published benchmark numbers in README
- `bench/` directory with reproducible scripts
- CI posts benchmark results on PRs

### Week 3-4: Documentation

| Task | Effort | Priority | Why |
|------|--------|----------|-----|
| README rewrite (problem→solution→quickstart) | 4hr | P0 | First impression |
| Getting Started guide (5-min quickstart) | 3hr | P0 | Reduce friction |
| Architecture overview (with diagram) | 3hr | P1 | Build credibility |
| Configuration reference | 2hr | P0 | Users need this |
| Contributing guide | 1hr | P1 | Community building |
| CHANGELOG.md | 1hr | P0 | Release notes |

---

## Part 2: Brand Identity & Web Presence

### Brand

| Item | Action | Timeline |
|------|--------|----------|
| Project name | Finalize (currently "Rust AI Gateway") | Week 1 |
| Domain | Register `<name>.dev` or `<name>.io` | Week 1 |
| GitHub org | Create or use existing | Week 1 |
| Logo | Simple wordmark or icon (Figma/Canva) | Week 2 |
| Color palette | 2-3 colors, consistent across materials | Week 2 |

**Name considerations**:
- "Rust AI Gateway" is descriptive but forgettable
- Short names: `aigate`, `rustgate`, `vortex`, `prism`
- Must not conflict with existing projects
- Check trademark availability

### Landing Page

| Component | Tech | Effort |
|-----------|------|--------|
| Single-page site | Astro, Next.js static, or Hugo | 4hr |
| Value proposition + CTA | Copy from thesis | 1hr |
| Benchmark highlights | Numbers from suite | 1hr |
| Quickstart code block | From README | 0.5hr |
| GitHub stars badge | Auto-updating | 0.5hr |
| "Book a demo" or "Contact" form | Simple form handler | 1hr |

**Host**: Cloudflare Pages or Vercel (free tier)

### SEO Foundation

| Action | Why | Effort |
|--------|-----|--------|
| `<title>` and `<meta description>` on landing page | Search visibility | 0.5hr |
| OpenGraph + Twitter Card meta tags | Social sharing | 0.5hr |
| `robots.txt` + `sitemap.xml` | Crawlability | 0.5hr |
| Structured data (JSON-LD) for SoftwareSourceCode | Rich snippets | 0.5hr |
| GitHub repo: topics, description, website link | GitHub SEO | 0.5hr |

**Target keywords** (low competition, high intent):
- "rust ai gateway"
- "multi-provider ai proxy"
- "openai proxy rust"
- "ai gateway self-hosted"
- "llm gateway enterprise"

### Content SEO

| Content | Target | Timeline |
|---------|--------|----------|
| Blog: "Why I built a Rust AI Gateway" | Launch post | Week 5 |
| Blog: "Rust vs Python for AI proxy performance" | Benchmark story | Week 6 |
| Blog: "Multi-provider AI routing architecture" | Technical depth | Week 7 |
| Dev.to cross-posts | Wider reach | Ongoing |

---

## Part 3: Marketing Materials

### Launch Day Package

1. **Blog post** (1500-2000 words)
   - Problem statement (multi-provider AI is hard)
   - Why existing solutions fall short (Python tax, vendor lock-in)
   - What this does differently (Rust, self-hosted, governance)
   - Architecture overview
   - Benchmark highlights
   - 5-minute quickstart
   - What's next

2. **Hacker News "Show HN" post**
   - Title: "Show HN: Rust AI Gateway – multi-provider AI routing, self-hosted"
   - First comment: technical details, benchmarks, motivation

3. **Reddit posts** (staggered, not simultaneous)
   - r/rust — "I built an AI gateway in Rust"
   - r/programming — "Rust vs Python for AI proxy performance"
   - r/MachineLearning — "Multi-provider AI routing with governance"
   - r/selfhosted — "Self-hosted AI gateway with rate limiting and cost tracking"

4. **Twitter/X thread** (5-8 tweets)
   - Problem → solution → benchmarks → CTA
   - Include benchmark screenshot/image
   - Tag relevant accounts (@rustlang, AI infra people)

5. **Dev.to / Medium article**
   - Cross-post of blog with canonical URL to landing page

### Pre-Launch Content (Week 3-5)

| Content | Channel | Purpose |
|---------|---------|---------|
| "Building in public" updates | Twitter/X | Build anticipation |
| Architecture decision records | Blog | Technical credibility |
| Benchmark preview numbers | Twitter/HN | Generate interest |
| "Why Rust for AI infra" | Blog | SEO + positioning |

### Design Partner Package

| Item | Purpose |
|------|---------|
| Early access invite | Exclusive feel |
| Onboarding guide | Reduce friction |
| Direct Slack/Discord channel | Support + feedback |
| "Founding user" badge in README | Incentive |
| Priority feature requests | Value exchange |

**Target**: 3-5 companies already using 2+ AI providers
**Channels**: Personal network, AI/ML Slack communities, LinkedIn outreach

---

## Part 4: Launch Coordination

### Week 5: Pre-Launch

| Day | Action |
|-----|--------|
| Mon | Finalize README, landing page, docs |
| Tue | Publish blog post (draft to design partners for review) |
| Wed | Prep HN post, Reddit posts, Twitter thread |
| Thu | Soft launch to design partners + personal network |
| Fri | Collect feedback, fix critical issues |

### Week 6: Launch Week

| Day | Action | Time (UTC) |
|-----|--------|------------|
| Mon | Publish blog post | 09:00 |
| Mon | Submit to HN | 09:30 |
| Mon | Post to r/rust | 10:00 |
| Mon | Twitter thread | 10:30 |
| Tue | Post to r/programming | 09:00 |
| Tue | Dev.to cross-post | 10:00 |
| Wed | Post to r/MachineLearning | 09:00 |
| Wed | Post to r/selfhosted | 10:00 |
| Thu-Fri | Respond to all issues/comments within 24hr |

**Timing**: Monday 09:00 US Eastern = peak HN traffic

**Launch Narrative**: "We're building the enterprise AI gateway. Here's documentation and binaries. Source is private — contact us for early access."

### Post-Launch (Week 6-8)

| Action | Cadence |
|--------|---------|
| GitHub issue response | <24hr |
| Bug fix releases | As needed |
| Follow-up blog post | Week 7 |
| Design partner testimonials | Week 7-8 |
| First consulting inquiry response | As received |

### Month 9+: Open-Source Launch (Second Event)

When source drops, it's a second launch:
- Blog post: "We're open-sourcing the AI gateway"
- HN/Reddit/Twitter blast (second wave)
- Community can now contribute
- Enterprise features remain BSL

---

## Part 5: Monetization Strategy

### Principle: Private Source = No License Complexity (Yet)

During months 0-9, source is private. No MIT vs BSL confusion. Enterprises get:
- Pre-built binaries
- Documentation
- Direct support (you)

When you open-source at month 9+, THEN define the BSL boundary.

### The Trigger for Open-Source

Don't open-source until:
- 10+ paying enterprises
- 1M+ collective requests/month
- Enterprise features stable (SSO, RBAC, audit)
- You have revenue to sustain development

### Phase 1: Private Binary Distribution (Month 1-9)

No license complexity. Enterprises get binaries + docs + support.

**Pricing (informal)**:
- Consulting: $150-250/hr for setup and integration
- Support contracts: $2,000-$5,000/year for priority support
- No formal license sales yet — build relationships first

### Phase 2: Open-Source + BSL (Month 9+)

Drop the source code. Define the BSL boundary:

**Free tier (MIT)**: Core routing, streaming relay, basic rate limiting, Docker deployment.

**Paid tier (BSL)**: SSO/SAML, RBAC, audit logging, cost dashboards, model access policies, priority support.

**Pricing (formal)**: $500-2,000/year per deployment (not per-seat). Consulting: $150-250/hr.

### Revenue Projection (Conservative)

| Month | Revenue | Source |
|-------|---------|--------|
| 1-3 | $0 | Free OSS investment |
| 4-5 | $0 | Labeled, not enforced |
| 6 | $2,000-$5,000 | First 2-3 enterprise licenses |
| 9 | $5,000-$8,000 | 5-10 licenses + consulting |
| 12 | $8,000-$11,000 | 10-15 licenses + consulting |

---

## Part 6: Conflict of Interest — Current Employer

### Risk Assessment

| Risk | Severity | Likelihood | Mitigation |
|------|----------|------------|------------|
| Employer claims ownership of work | High | Medium | Document personal time, use personal设备, avoid employer resources |
| Employer IP overlaps with gateway | High | Low | Review employment agreement, avoid employer-specific code |
| Non-compete clause | Medium | Low | Check employment contract, consult lawyer |
| Moonlighting policy violation | Medium | Medium | Disclose if required, get written approval |
| Employer uses gateway internally | Low | Low | This is actually beneficial |

### Recommended Actions

1. **Review employment agreement NOW**
   - Check for IP assignment clauses
   - Check for non-compete/non-solicit clauses
   - Check for moonlighting/disclosure requirements
   - Document any constraints

2. **Document personal time**
   - Track hours (use a timesheet)
   - Use personal devices for development
   - Use personal accounts (GitHub, cloud services)
   - Avoid using employer email for gateway-related communication

3. **Separation of concerns**
   - Don't use employer-provided code, tools, or data
   - Don't develop during work hours
   - Don't use employer trademarks or branding
   - Don't reference employer in marketing materials

4. **Consider disclosure**
   - If employment agreement requires it, disclose the project
   - Frame as "personal open-source project, no conflict"
   - Get written acknowledgment if possible

5. **Tax implications**
   - Side income may be taxable
   - Consult accountant about deductions (domain, hosting, etc.)
   - Consider forming an LLC for liability protection

6. **If employer is in AI space**
   - Higher conflict risk
   - Be extra careful about overlap
   - Consider delaying launch if non-compete is broad
   - Consult lawyer before proceeding

### Red Flags

- Employment agreement says "all work-related IP belongs to employer"
- Non-compete clause covers AI/infrastructure for 1-2 years
- Employer is building a competing product
- Employer has strict moonlighting policy

### Green Flags

- Employment agreement only covers work done during employment hours
- No non-compete clause
- Employer encourages open-source contributions
- No overlap with employer's products

---

## Part 7: Launch Checklist

### Week 1-2: Foundation
- [ ] Review employment agreement for IP/non-compete clauses
- [ ] Finalize project name and domain
- [ ] Set up GitHub org + repo transfer (if needed)
- [ ] Create Dockerfile + docker-compose.yml
- [ ] Set up GitHub Actions release workflow
- [ ] Build binary releases (Linux, macOS)

### Week 2-3: Benchmarks
- [ ] Implement mock provider
- [ ] Run streaming latency benchmarks
- [ ] Run throughput benchmarks
- [ ] Run memory benchmarks
- [ ] Run competitive comparison vs LiteLLM
- [ ] Publish benchmark numbers

### Week 3-4: Documentation
- [ ] Rewrite README (problem→solution→quickstart)
- [ ] Create Getting Started guide
- [ ] Write Architecture overview
- [ ] Write Configuration reference
- [ ] Create CHANGELOG.md

### Week 4-5: Brand & Web
- [ ] Design logo
- [ ] Build landing page
- [ ] Set up SEO (meta tags, sitemap, structured data)
- [ ] Write launch blog post
- [ ] Prep HN/Reddit/Twitter content

### Week 5-6: Partners & Launch
- [ ] Recruit 3-5 design partners
- [ ] Soft launch to personal network
- [ ] Fix critical feedback
- [ ] Execute launch day plan
- [ ] Respond to all issues/comments

### Week 6-8: Post-Launch
- [ ] Follow-up blog post
- [ ] Collect testimonials from design partners
- [ ] First consulting engagement
- [ ] Monitor for open-source trigger (10+ paying enterprises, 1M+ requests/month)

### Month 9+: Open-Source Launch (Second Event)
- [ ] Drop source code to public repo
- [ ] Blog post: "We're open-sourcing the AI gateway"
- [ ] HN/Reddit/Twitter blast (second wave)
- [ ] Define BSL boundary for enterprise features
- [ ] Publish pricing page

---

## Success Criteria (Month 6)

| Metric | Target |
|--------|--------|
| GitHub stars | 200+ (docs repo) |
| Active deployments | 10+ |
| Enterprise customers | 3-5 (paying for support) |
| Monthly revenue | $2,000-$5,000 (consulting + support) |
| Consulting inquiries | 3-5 |
| Blog post views | 10,000+ |
| HN front page | Yes |

---

## Risk Register

| Risk | Impact | Likelihood | Mitigation |
|------|--------|------------|------------|
| Employer IP conflict | High | Medium | Review agreement, document time |
| No design partners | Medium | Medium | Start outreach now, offer value |
| Benchmarks underwhelming | High | Low | Optimize before publishing |
| Launch day no traction | Medium | Medium | Pre-launch seeding, design partners |
| Enterprise features delayed | Medium | High | Cut scope, ship RBAC only |
| Burnout (12hr/week) | High | Medium | Prioritize ruthlessly, delegate |
| Open-source trigger never fires | Medium | Low | If no demand by month 12, open-source anyway |
| "Private source" perception risk | Medium | Low | Transparent docs, binary distribution, direct support |

---

*Created: 2026-09-15*
*Review: Weekly until launch*
