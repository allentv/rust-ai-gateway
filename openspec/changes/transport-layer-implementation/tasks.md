## Implementation Order

```
Phase 1: HTTPS/TLS termination (foundation)
    ↓
Phase 2: HTTP/2 + ALPN (depends on TLS)
    ↓
Phase 3: HTTP/3 QUIC (depends on TLS + ALPN)
    ↓
Phase 4: ACME Let's Encrypt (depends on TLS)

Phase 5: Provider connection pooling + mTLS (independent, parallel with Phase 1-4)
Phase 6: TLS for outbound webhooks (independent, parallel with Phase 1-4)
Phase 7: Connection limits (independent, parallel with Phase 1-4)

Phase 8: Verification (after all above)
```

---

## 1. HTTPS/TLS Termination (foundation — must be first)

- [x] 1.1 Add `TlsConfig` struct to `gateway-config/src/schema/core.rs` with `enabled`, `cert_file`, `key_file`, `certificates` (SNI) fields
- [x] 1.2 Add `tls: Option<TlsConfig>` to `ServerConfig` with default `None`
- [x] 1.3 Add `axum-server` dependency with `rustls` feature to workspace `Cargo.toml`
- [x] 1.4 Update `gateway-api/src/main.rs` to load TLS config and use `axum_server::bind_rustls()` when TLS is enabled
- [x] 1.5 Add TLS config validation in `gateway-config/src/validation/mod.rs`
- [x] 1.6 Create test certificates in `fixtures/tls/` for testing
- [x] 1.7 Add unit tests for TLS config schema (defaults, serde roundtrip, validation)
- [x] 1.8 Add integration test: gateway starts with TLS enabled and serves HTTPS
- [x] 1.9 Update `config/example.yaml` with TLS configuration example

## 2. HTTP/2 + ALPN (depends on Phase 1)

- [x] 2.1 Add `Http2Config` struct to `gateway-config/src/schema/core.rs` with `enabled`, `max_concurrent_streams`, `initial_window_size` fields
- [x] 2.2 Add `http2: Option<Http2Config>` to `ServerConfig` with default `None`
- [x] 2.3 Configure HTTP/2 in `axum_server::bind_rustls()` builder
- [x] 2.4 Add ALPN protocol negotiation (h2, http/1.1) in TLS config
- [x] 2.5 Add unit tests for HTTP/2 config schema
- [x] 2.6 Add integration test: gateway accepts HTTP/2 connections via ALPN
- [x] 2.7 Update `config/example.yaml` with HTTP/2 configuration example

## 3. HTTP/3 (QUIC) (depends on Phase 1 + 2)

- [x] 3.1 Add `Http3Config` struct to `gateway-config/src/schema/core.rs` with `enabled`, `port`, `max_idle_timeout`, `max_concurrent_streams` fields
- [x] 3.2 Add `http3: Option<Http3Config>` to `ServerConfig` with default `None`
- [x] 3.3 Add `quinn` dependency to workspace `Cargo.toml`
- [x] 3.4 Implement QUIC listener in `gateway-api/src/main.rs` alongside TCP listener
- [x] 3.5 Configure TLS 1.3 for QUIC (required by spec)
- [x] 3.6 Implement 0-RTT connection support
- [x] 3.7 Add unit tests for HTTP/3 config schema
- [x] 3.8 Add integration test: gateway accepts QUIC connections
- [x] 3.9 Update `config/example.yaml` with HTTP/3 configuration example

## 4. ACME (Let's Encrypt) (depends on Phase 1)

- [x] 4.1 Add `AcmeConfig` struct to `gateway-config/src/schema/core.rs` with `enabled`, `email`, `domains`, `storage`, `challenge` fields
- [x] 4.2 Add `acme: Option<AcmeConfig>` to `TlsConfig`
- [x] 4.3 Add `acme-middleware` dependency to workspace `Cargo.toml`
- [x] 4.4 Implement ACME certificate provisioning in `gateway-api/src/main.rs`
- [x] 4.5 Implement automatic certificate renewal before expiry
- [x] 4.6 Implement HTTP-01 and TLS-ALPN-01 challenge support
- [x] 4.7 Add unit tests for ACME config schema
- [x] 4.8 Add integration test: ACME provisions certificate (mock ACME server)
- [x] 4.9 Update `config/example.yaml` with ACME configuration example

## 5. Provider Connection Pooling + mTLS (independent — can run in parallel with Phases 1-4)

- [x] 5.1 Add `ConnectionPoolConfig` struct to `gateway-config/src/schema/core.rs` with `max_idle_per_host`, `max_idle_duration`, `max_connections` fields
- [x] 5.2 Add `MtlsConfig` struct to `gateway-config/src/schema/core.rs` with `client_cert`, `client_key`, `ca_cert`, `verify` fields
- [x] 5.3 Add `connection_pool: Option<ConnectionPoolConfig>` and `tls: Option<MtlsConfig>` to `ProviderConfig`
- [x] 5.4 Update `gateway-core/src/providers/` to configure `reqwest::ClientBuilder` with connection pool settings
- [x] 5.5 Update provider initialization to load client certificates for mTLS when configured
- [x] 5.6 Add unit tests for connection pool and mTLS config schemas
- [x] 5.7 Add integration test: provider uses connection pooling across requests
- [x] 5.8 Add integration test: provider authenticates via mTLS
- [x] 5.9 Update `config/example.yaml` with provider connection pool and mTLS examples

## 6. TLS for Outbound Webhooks (independent — can run in parallel with Phases 1-4)

- [x] 6.1 Add `WebhookTlsConfig` struct to `gateway-config/src/schema/events.rs` with `verify`, `ca_cert` fields
- [x] 6.2 Add `tls: Option<WebhookTlsConfig>` to webhook configuration
- [x] 6.3 Update `gateway-events/src/webhook.rs` to configure `reqwest::ClientBuilder` with TLS settings
- [x] 6.4 Add unit tests for webhook TLS config schema
- [x] 6.5 Add integration test: webhook verifies server certificate
- [x] 6.6 Add integration test: webhook uses custom CA certificate
- [x] 6.7 Update `config/example.yaml` with webhook TLS configuration example

## 7. Connection Limits (independent — can run in parallel with Phases 1-4)

- [x] 7.1 Add `ConnectionLimits` struct to `gateway-config/src/schema/core.rs` with `max_connections`, `max_connections_per_ip`, `max_concurrent_requests` fields
- [x] 7.2 Add `limits: Option<ConnectionLimits>` to `ServerConfig`
- [x] 7.3 Implement global connection limit middleware in `gateway-core/src/middleware/`
- [x] 7.4 Implement per-IP connection limit tracking
- [x] 7.5 Return `503 Service Unavailable` when limits exceeded
- [x] 7.6 Add unit tests for connection limits config schema
- [x] 7.7 Add integration test: gateway rejects connections when global limit exceeded
- [x] 7.8 Add integration test: gateway rejects connections when per-IP limit exceeded
- [x] 7.9 Update `config/example.yaml` with connection limits configuration example

## 8. Verification (after all above)

- [x] 8.1 Run `mise run check` (fmt + lint + test) — all tests pass
- [x] 8.2 Run `cargo clippy --workspace -- -D warnings` — no warnings
- [x] 8.3 Run `cargo fmt --check` — formatting clean
- [x] 8.4 Smoke test: gateway starts with full TLS config and serves HTTPS
- [x] 8.5 Smoke test: HTTP/2 and HTTP/3 connections work
- [x] 8.6 Smoke test: provider connection pooling and mTLS work
- [x] 8.7 Smoke test: connection limits reject excess connections
