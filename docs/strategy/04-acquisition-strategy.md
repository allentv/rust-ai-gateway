# Acquisition Strategy

## Thesis

An acquisition is a valid exit path, but requires building the business first. Don't optimize for acquisition — optimize for revenue and adoption. Acquisition becomes a natural outcome.

## Who Would Acquire

### Primary Targets

| Company | Why They'd Care | What They'd Want |
|---|---|---|
| **Cloudflare** | Already have Workers AI gateway — would buy for Rust talent + enterprise routing logic | Team, codebase, enterprise customers |
| **Kong** | API gateway company, AI is their next growth area | Enterprise customers, AI-specific routing IP |
| **HashiCorp** (IBM) | Infrastructure tooling, service mesh | Enterprise adoption, Rust expertise |
| **Vercel/Netlify** | Deployment platforms adding AI features | User base, integration with AI workflows |

### Secondary Targets

| Company | Interest Level | Notes |
|---|---|---|
| **AWS/Azure/GCP** | Low | Usually build in-house, only acquire for strategic market position |
| **Datadog/New Relic** | Medium | Observability + AI monitoring could be compelling |
| **Postman** | Medium | API lifecycle, AI API testing angle |

## What Makes a Small OSS Project Acquisition-Worthy

1. **Users**: 50+ active deployments (not just GitHub stars)
2. **Revenue**: Even $50k-100k ARR signals product-market fit
3. **Enterprise logos**: 2-3 recognizable companies using it = leverage
4. **Technical moat**: Something they'd struggle to build in 6 months
5. **Community**: Active contributors, not just a solo project

## Acquisition Types

### Acqui-hire ($500k-$2M)

- They buy the tech and you join their team
- Common at early stage (50 users, pre-revenue or low revenue)
- Good outcome for solo developer

### Strategic Acquisition ($5M-$20M)

- They buy for market position, customers, or IP
- Requires proven revenue ($200k+ ARR) and enterprise adoption
- 12-18 month timeline to reach this stage

### Full Acquisition ($20M+)

- Rare for infrastructure tools at this scale
- Requires significant revenue, market position, competitive moat
- 24+ month timeline

## Timeline to Acquisition Readiness

| Milestone | Timeline | What It Proves |
|---|---|---|
| Working product | Month 3 | Technical capability |
| 3-5 enterprise users | Month 4-6 | Product-market fit |
| $50k ARR | Month 8-10 | Revenue traction |
| 50+ deployments | Month 10-12 | Market adoption |
| Acquisition conversation | Month 12-18 | Exit readiness |

## What to Optimize For (If Acquisition Is the Goal)

1. **Enterprise adoption over user count** — one Fortune 500 > 100 hobbyists
2. **Revenue over stars** — acquirers buy revenue, not GitHub activity
3. **Documentation quality** — lowers barrier to adoption, shows you're serious
4. **Integration story** — Docker, Helm, Terraform provider (enterprise deployment)
5. **Clean codebase** — acquirers will audit the code

## Acquisition Pitch (What to Say)

When approaching potential acquirers:

> "We have [X] companies using this in production, generating $[Y] ARR. The gateway handles [Z] concurrent streams with [N]ms p99 overhead. Enterprise features include RBAC, audit logging, and cost dashboards. We're the only Rust-native, self-hosted, multi-provider AI gateway in the market."

## Risk: Don't Optimize for Acquisition Too Early

- Building for acquisition ≠ building for users
- Acquirers want to see a real business, not a demo
- Revenue and adoption are the proof points
- The gateway needs to work in production, not just compile

## Realistic Outcome at 12hr/Week for 6 Months

- **Most likely**: Acqui-hire territory ($500k-$2M)
- **Stretch**: Strategic acquisition ($5M-$10M) if traction is strong
- **Unlikely**: Full acquisition ($20M+) — requires more time and traction

**Recommendation**: Build the business first (revenue, adoption). Acquisition conversations happen naturally after that.
