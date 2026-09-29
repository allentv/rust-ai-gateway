## Context

The gateway serves plain HTTP via `axum::serve` with `TcpListener`. No TLS, HTTP/2, HTTP/3, or connection management exists. Dependencies (`reqwest` with `rustls-tls`, `hyper-rustls`, `tokio-rustls`, `quinn`) are in Cargo.lock but not configured.

## Goals / Non-Goals

**Goals:**
- Enable HTTPS/TLS termination for inbound connections
- Support HTTP/2 and HTTP/3 (QUIC) for performance
- Add provider connection pooling and mTLS
- Add ACME (Let's Encrypt) automatic certificate provisioning
- Add connection limits (global and per-IP)

**Non-Goals:**
- Cloud deployment modules (AWS, Azure, GCP)
- Kubernetes operator integration
- Hardware TLS acceleration
- Web UI changes

## Decisions

### 1. TLS Implementation: `axum-server` with `rustls` feature

Use `axum-server` for TLS termination. It wraps `hyper` and `tokio-rustls`, providing a drop-in TLS layer for axum.

*Alternative rejected*: `tokio-rustls` directly — lower-level, requires manual HTTP server setup, more code to maintain.

### 2. HTTP/2: `hyper` with `http2` feature

Enable HTTP/2 via `hyper`'s built-in support. Configure via `axum-server`'s builder.

*Alternative rejected*: `h2` crate directly — `hyper` already handles HTTP/2 framing.

### 3. HTTP/3 (QUIC): `quinn` crate

Use `quinn` for QUIC/HTTP3 support. Run alongside HTTP/2 on a separate UDP port.

*Alternative rejected*: `s2n-quinn` — AWS-specific, less community adoption.

### 4. Provider Connection Pooling: `reqwest::ClientBuilder`

Configure `reqwest` connection pool via `ClientBuilder::pool_max_idle_per_host()` and `pool_idle_timeout()`. Existing `reqwest` dependency already supports this.

### 5. mTLS: `reqwest::ClientBuilder::identity()`

Use `reqwest`'s built-in mTLS support via `identity()` method for per-provider client certificates.

### 6. ACME: `acme-middleware` crate

Use `acme-middleware` for Let's Encrypt integration. Supports HTTP-01 and TLS-ALPN-01 challenges.

*Alternative rejected*: `rustls-acme` — lower-level, requires manual challenge handling.

### 7. Connection Limits: `tower::limit::ConcurrencyLimitLayer`

Use Tower's built-in concurrency limit layer for global limits. Per-IP limits require custom middleware.

*Alternative rejected*: `governor` — already used for rate limiting, but connection limits are different (connections vs requests).

## Risks / Trade-offs

- [HTTP/3 requires UDP] → Cloud load balancers may not support UDP; document as deployment requirement
- [ACME requires port 80/443 open] → Standard for web servers, but may conflict with existing services
- [mTLS increases complexity] → Only needed for high-security provider connections; make optional
- [Connection limits may cause 503s] → Document tuning guidelines; make limits configurable
