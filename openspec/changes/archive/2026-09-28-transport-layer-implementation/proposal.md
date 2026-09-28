## Why

The gateway currently serves plain HTTP with no TLS termination, HTTP/2, HTTP/3, or connection management. Production deployments require HTTPS for security compliance, HTTP/2 for multiplexing efficiency, HTTP/3 for low-latency connections, and proper connection pooling for provider reliability. The transport-layer spec defines these requirements; this change implements them in self-contained phases.

## What Changes

- Add TLS termination with certificate loading (file paths and env vars)
- Add HTTP/2 support with ALPN negotiation
- Add HTTP/3 (QUIC) support with 0-RTT
- Add provider connection pooling with configurable limits
- Add mTLS for outbound provider connections
- Add TLS for outbound webhook connections
- Add ACME (Let's Encrypt) automatic certificate provisioning
- Add connection limits (global and per-IP)

## Capabilities

### New Capabilities

None — implementing existing spec.

### Modified Capabilities

- `transport-layer`: No spec changes; all 9 requirements already defined. Implementation only.

## Non-Goals

- Cloud deployment modules (AWS, Azure, GCP) — separate work
- Kubernetes operator integration — separate work
- Hardware TLS acceleration — future optimization
