# Monetization Strategy

## Revenue Models Considered

### 1. Open Core (Recommended)

Free tier: core gateway — routing, basic middleware, streaming relay.

Paid tier: enterprise features behind commercial license.

**Pros**: Proven model (Kong, Traefik, PostHog), maximizes adoption, clear upgrade path.

**Cons**: Requires defining the free/paid boundary carefully.

### 2. Managed Cloud Offering

Hosted version of the gateway. Enterprises pay to run it.

**Pros**: Recurring revenue, lower barrier to adoption.

**Cons**: Requires infrastructure, ops, customer support. Not realistic at 12hr/week solo.

**Recommendation**: Phase 3 option (month 6+), not initial focus.

### 3. Support + Consulting

Charge for setup, integration, and production support.

**Pros**: Real revenue from day one, builds relationships.

**Cons**: Not passive income, time-for-money tradeoff.

**Recommendation**: Start in parallel with OSS adoption.

### 4. GitHub Sponsors / Donations

Community funding for OSS maintenance.

**Pros**: Low effort, supplemental income.

**Cons**: Unpredictable, rarely enough to live on.

**Recommendation**: Supplemental only, not primary revenue.

## Case Study: FastAPI (tiangolo)

### How tiangolo monetizes

1. **OSS framework** (FastAPI) — free, 100k+ stars, 500M+ PyPI downloads
2. **FastAPI Cloud** — managed deployment platform ($20/seat/month Pro tier)
3. **VC funding** — Sequoia Capital backed FastAPI Cloud
4. **GitHub Sponsors** — supplemental income

### Key lessons

- tiangolo built the framework's reputation over 5+ years while employed elsewhere
- Monetization came from the **layer on top** (cloud hosting), not the framework itself
- The cloud offering was launched on the back of established reputation
- Enterprise features (SSO/SAML, RBAC, audit logs, SOC 2) drive the paid tier

### What we can learn

- Don't monetize the core — monetize the enterprise layer
- Build reputation first, revenue second
- Enterprise features (governance, compliance, cost control) are what companies pay for
- The managed offering is a later-stage play, not day one

## Recommended Monetization Path

### Phase 1: Months 1-3 (Free OSS)

No revenue. Investment phase.

- Ship core gateway
- Get 3-5 real users (design partners)
- Build testimonials and adoption

### Phase 2: Months 4-6 (Open Core + Consulting)

First revenue.

**Enterprise License (BSL)**:

| Feature | Free (OSS) | Paid (Commercial) |
|---|---|---|
| Core routing | ✓ | ✓ |
| Streaming relay | ✓ | ✓ |
| Basic rate limiting | ✓ | ✓ |
| Docker deployment | ✓ | ✓ |
| RBAC + SSO/SAML | ✗ | ✓ |
| Audit logging | ✗ | ✓ |
| Cost dashboards | ✗ | ✓ |
| Model access policies | ✗ | ✓ |
| Usage quotas | ✗ | ✓ |
| Priority support | ✗ | ✓ |

**Pricing**: $500-2,000/year per company (per-deployment, not per-seat).

**Consulting**: $150-250/hr for deployment and integration help.

### Phase 3: Month 6+ (Choose Path)

**Option A: Managed Cloud** (VC path)
- Build hosted version
- Need to raise funding
- Higher ceiling, higher risk

**Option B: Enterprise Sales + Consulting** (bootstrap path)
- Sell support contracts ($2,000-$10,000/year)
- Consulting engagements ($5,000-$15,000 each)
- More predictable, fits solo developer constraints

## Revenue Projections

| Income Stream | Month 3-6 | Month 6-12 |
|---|---|---|
| Consulting (1 engagement/mo) | $1,500-$3,000/mo | $3,000-$6,000/mo |
| Enterprise licenses (5-10 cos) | $0 | $2,000-$5,000/mo |
| **Total side income** | $1,500-$3,000/mo | $5,000-$11,000/mo |

## License Choice

**BSL (Business Source License)** recommended:

- Source available, free for most uses
- Commercial SaaS competitors can't offer it as a service
- Companies can self-host for free
- Enterprises can buy commercial license for support + enterprise features

Not MIT/Apache (hard to monetize later) and not AGPL (enterprises hate it).
