# Complete OpenSpec Archive-to-Specs Mapping

## Archive Directory Structure
`openspec/changes/archive/` contains 16 archived changes.

## Spec-to-Archive Cross-Reference

### Implemented (archived changes exist)
| Spec | Archived Change(s) |
|---|---|
| persistence-layer | 2026-09-20-persistence-layer |
| playground-ui | 2026-09-20-playground-ui |
| rate-limiting | 2026-09-20-rate-limit-per-key |
| observability | 2026-09-20-telemetry-metrics |
| api-key-management | 2026-09-23-api-key-management |
| event-api | 2026-09-23-event-api |
| http-api | 2026-09-23-openapi-spec |
| telemetry-storage | 2026-09-23-telemetry-export |
| cost-metering | 2026-09-23-usage-cost-headers |
| user-management | 2026-09-23-user-management |
| local-observability-stack | 2026-09-25-local-observability-stack |
| plugin-system | 2026-09-25-plugin-system |
| cache-instances-wiring | 2026-09-26-cache-instances-wiring |
| configuration | 2026-09-26-config-hot-reload |
| mcp-api + mcp-client | 2026-09-27-mcp-api-client-specs |
| mcp-gateway | 2026-09-27-mcp-gateway |

### Implemented (no dedicated archive — core infrastructure)
| Spec | Notes |
|---|---|
| authentication | Core auth middleware, no separate archive |
| cli | Config validation and management tool |
| pluggable-cache | CacheBackend trait and implementations |
| provider-abstraction | Unified provider interface with 50+ providers |
| request-routing | Provider selection with fallback logic |
| response-caching | Deduplication middleware with moka cache |

### Partially Implemented
| Spec | Notes |
|---|---|
| terraform-provider | 6 resources + 1 data source; governance/PII/retention/cloud modules deferred |
| telemetry-storage | OTLP exporter done; RustFS object storage deferred |
| usage-telemetry | Core telemetry done; local file storage and advanced backends not implemented |
| web-ui | Layer 1 (Playground) in progress; Layers 2-6 planned |

### Unimplemented (no archived changes)
| Spec | Notes |
|---|---|
| a2a-gateway | Agent-to-Agent protocol support |
| benchmarking | Performance benchmarks and mock provider infrastructure |
| enterprise-features | SSO, virtual keys, RBAC, audit logging, compliance |
| feature-flags | Configuration-driven feature flag management |
| governance | Policy engine, PII detection, content filtering, routing policies |
| kagent-integration | Kubernetes agent runtime integration |
| production-readiness | Graceful shutdown, health probes, Docker/K8s, CI/CD, E2E tests |
| transport-layer | HTTPS/TLS, HTTP/3, mTLS, connection pooling |

## Summary Statistics
- **Total specs**: 34
- **Archived changes**: 16
- **Specs with archived changes**: 16 (some archive entries cover multiple specs)
- **Core specs (implemented without archive)**: 6
- **Partially implemented**: 4
- **Unimplemented**: 8
