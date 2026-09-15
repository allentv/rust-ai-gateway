# Non-Implementation Tasks

Tracks marketing, business, legal, and infrastructure work outside of code. Implementation tasks live in `openspec/changes/`.

---

## Phase 1: Foundation (Weeks 1-2)

**Goal**: Legal reviewed, brand identity established, project has its own identity.

### Legal & Compliance
- [ ] Review employment agreement for IP assignment clauses
- [ ] Check for non-compete/non-solicit clauses
- [ ] Check for moonlighting/disclosure requirements
- [ ] Document any constraints
- [ ] Consult lawyer if needed

### Project Identity (Separate from You)
- [ ] Finalize project name (currently "Rust AI Gateway")
- [ ] Check trademark availability
- [ ] Register domain (<name>.dev or <name>.io)
- [ ] Create GitHub organization (not personal account)
- [ ] Create project Twitter/X account
- [ ] Create project email (hello@<project>.dev)
- [ ] Create LinkedIn company page
- [ ] Create Discord/Slack community
- [ ] Design logo (simple wordmark or icon)
- [ ] Choose color palette (2-3 colors)
- [ ] Create favicon and social media assets

### Licensing
- [ ] Draft BSL 1.1 license (customize licensor, change date)
- [ ] Draft MIT license for core
- [ ] Create LICENSE and EE_LICENSE files (copyright: "<Project> Contributors")

---

## Phase 2: Build (Weeks 2-4)

**Goal**: Landing page, documentation, and benchmarks ready for launch.

### Landing Page
- [ ] Build single-page site (Astro, Next.js static, or Hugo)
- [ ] Write value proposition copy
- [ ] Add benchmark highlights
- [ ] Add quickstart code block
- [ ] Add GitHub stars badge
- [ ] Add "Book a demo" or "Contact" form
- [ ] Host on Cloudflare Pages or Vercel (free tier)

### SEO Foundation
- [ ] Add `<title>` and `<meta description>` to landing page
- [ ] Add OpenGraph + Twitter Card meta tags
- [ ] Create `robots.txt` + `sitemap.xml`
- [ ] Add structured data (JSON-LD) for SoftwareSourceCode
- [ ] Add GitHub repo topics, description, website link

### Distribution
- [ ] Set up Docker Hub account
- [ ] Set up GHCR (GitHub Container Registry)
- [ ] Create Dockerfile (multi-stage build)
- [ ] Create docker-compose.yml (gateway + Redis)
- [ ] Set up GitHub Actions release workflow
- [ ] Build binary releases (Linux amd64/arm64, macOS)

### Documentation
- [ ] Write deployment documentation
- [ ] Create example configurations for common use cases
- [ ] Write troubleshooting guide

### Monitoring
- [ ] Set up Grafana Cloud (free tier) for metrics
- [ ] Create example Grafana dashboard
- [ ] Write monitoring documentation

---

## Phase 3: Pre-Launch (Weeks 4-5)

**Goal**: Design partners recruited, content ready, launch week prepped.

### Design Partner Program
- [ ] Define what design partners get (early access, input on features, priority support, "founding user" badge)
- [ ] Identify 3-5 target companies (already using 2+ AI providers)
- [ ] Draft outreach message
- [ ] Send LinkedIn outreach to AI engineering leads
- [ ] Post in AI/ML Slack communities
- [ ] Create onboarding guide for design partners
- [ ] Set up feedback collection (GitHub Discussions)
- [ ] Create Slack/Discord channel for design partners

### Content
- [ ] Blog: "Why I built a Rust AI Gateway" (launch post)
- [ ] Blog: "Rust vs Python for AI proxy performance"
- [ ] Blog: "Multi-provider AI routing architecture"
- [ ] Dev.to cross-posts (weekly)

### Pre-Launch Marketing
- [ ] Build anticipation with "building in public" tweets
- [ ] Publish architecture decision records
- [ ] Share benchmark preview numbers
- [ ] Write "Why Rust for AI infra" blog post

### Metrics Setup
- [ ] Set up GitHub Insights
- [ ] Set up Plausible or Fathom (privacy-friendly)
- [ ] Create tracking spreadsheet for enterprise inquiries, consulting, revenue

---

## Phase 4: Launch (Week 6)

**Goal**: Execute launch day plan, maximum visibility.

### Launch Day Execution
- [ ] Publish blog post (09:00 UTC)
- [ ] Submit to HN "Show HN" (09:30)
- [ ] Post to r/rust (10:00)
- [ ] Twitter thread (10:30)
- [ ] Post to r/programming (Tuesday 09:00)
- [ ] Dev.to cross-post (Tuesday 10:00)
- [ ] Post to r/MachineLearning (Wednesday 09:00)
- [ ] Post to r/selfhosted (Wednesday 10:00)

---

## Phase 5: Post-Launch (Weeks 6-8)

**Goal**: Follow-up, collect testimonials, start consulting pipeline.

### Follow-Up
- [ ] Respond to all GitHub issues/comments within 24hr
- [ ] Engage with HN/Reddit discussions
- [ ] Write follow-up blog post on architecture decisions

### Testimonials
- [ ] Follow up with design partners for public testimonials
- [ ] Collect 2-3 quotes for landing page

### Consulting Pipeline
- [ ] Define consulting offerings (setup, integration, custom features)
- [ ] Set up consulting inquiry form
- [ ] Create statement of work template
- [ ] Set up invoicing (Stripe, PayPal, etc.)

---

## Phase 6: Growth (Months 3-6)

**Goal**: Enterprise outreach, first revenue, build toward open-source trigger.

### Business Setup (When First Revenue Arrives)
- [ ] Decide: LLC or sole proprietorship
- [ ] Register business entity (if LLC)
- [ ] Open business bank account
- [ ] Set up accounting (QuickBooks, Wave, etc.)
- [ ] Consult accountant on tax implications

### Enterprise Outreach
- [ ] Identify 10 target enterprises
- [ ] Draft outreach message
- [ ] Send LinkedIn messages to AI engineering leads
- [ ] Attend AI/ML meetups (virtual or in-person)
- [ ] Speak at conferences (submit CFPs)

### Partnerships
- [ ] Identify potential integration partners (AI providers, observability tools)
- [ ] Reach out to complementary projects
- [ ] Explore co-marketing opportunities

### Metrics & Tracking
- [ ] Track enterprise inquiries (weekly)
- [ ] Track consulting engagements (monthly)
- [ ] Track revenue (monthly)
- [ ] Track active deployments (monthly)

---

## Phase 7: Open-Source (Month 9+)

**Goal**: Drop source code, define BSL boundary, second launch event.

### Preparation
- [ ] Clean up source code for public release
- [ ] Add license headers to all source files
- [ ] Write CONTRIBUTING.md
- [ ] Create CODE_OF_CONDUCT.md
- [ ] Set up GitHub Sponsors (if applicable)
- [ ] Define BSL boundary for enterprise features
- [ ] Publish pricing page

### Launch
- [ ] Drop source code to public repo
- [ ] Blog post: "We're open-sourcing the AI gateway"
- [ ] HN/Reddit/Twitter blast (second wave)
- [ ] Engage with community contributions

---

*Created: 2026-09-15*
*Review: Weekly*
