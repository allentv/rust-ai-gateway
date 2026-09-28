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

- [ ] 1.1 Add `TlsConfig` struct to `gateway-config/src/schema/core.rs` with `enabled`, `cert_file`, `key_file`, `certificates` (SNI) fields
- [ ] 1.2 Add `tls: Option<TlsConfig>` to `ServerConfig` with default `None`
- [ ] 1.3 Add `axum-server` dependency with `rustls` feature to workspace `Cargo.toml`
- [ ] 1.4 Update `gateway-api/src/main.rs` to load TLS config and use `axum_server::bind_rustls()` when TLS is enabled
- [ ] 1.5 Add TLS config validation in `gateway-config/src/validation/mod.rs`
- [ ] 1.6 Create test certificates in `fixtures/tls/` for testing
- [ ] 1.7 Add unit tests for TLS config schema (defaults, serde roundtrip, validation)
- [ ] 1.8 Add integration test: gateway starts with TLS enabled and serves HTTPS
- [ ] 1.9 Update `config/example.yaml` with TLS configuration example

## 2. HTTP/2 + ALPN (depends on Phase 1)

- [ ] 2.1 Add `Http2Config` struct to `gateway-config/src/schema/core.rs` with `enabled`, `max_concurrent_streams`, `initial_window_size` fields
- [ ] 2.2 Add `http2: Option<Http2Config>` to `ServerConfig` with default `None`
- [ ] 2.3 Configure HTTP/2 in `axum_server::bind_rustls()` builder
- [ ] 2.4 Add ALPN protocol negotiation (h2, http/1.1) in TLS config
- [ ] 2.5 Add unit tests for HTTP/2 config schema
- [ ] 2.6 Add integration test: gateway accepts HTTP/2 connections via ALPN
- [ ] 2.7 Update `config/example.yaml` with HTTP/2 configuration example

## 3. HTTP/3 (QUIC) (depends on Phase 1 + 2)

- [ ] 3.1 Add `Http3Config` struct to `gateway-config/src/schema/core.rs` with `enabled`, `port`, `max_idle_timeout`, `max_concurrent_streams` fields
- [ ] 3.2 Add `http3: Option<Http3Config>` to `ServerConfig` with default `None`
- [ ] 3.3 Add `quinn` dependency to workspace `Cargo.toml`
- [ ] 3.4 Implement QUIC listener in `gateway-api/src/main.rs` alongside TCP listener
- [ ] 3.5 Configure TLS 1.3 for QUIC (required by spec)
- [ ] 3.6 Implement 0-RTT connection support
- [ ] 3.7 Add unit tests for HTTP/3 config schema
- [ ] 3.8 Add integration test: gateway accepts QUIC connections
- [ ] 3.9 Update `config/example.yaml` with HTTP/3 configuration example

## 4. ACME (Let's Encrypt) (depends on Phase 1)

- [ ] 4.1 Add `AcmeConfig` struct to `gateway-config/src/schema/core.rs` with `enabled`, `email`, `domains`, `storage`, `challenge` fields
- [ ] 4.2 Add `acme: Option<AcmeConfig>` to `TlsConfig`
- [ ] 4.3 Add `acme-middleware` dependency to workspace `Cargo.toml`
- [ ] 4.4 Implement ACME certificate provisioning in `gateway-api/src/main.rs`
- [ ] 4.5 Implement automatic certificate renewal before expiry
- [ ] 4.6 Implement HTTP-01 and TLS-ALPN-01 challenge support
- [ ] 4.7 Add unit tests for ACME config schema
- [ ] 4.8 Add integration test: ACME provisions certificate (mock ACME server)
- [ ] 4.9 Update `config/example.yaml` with ACME configuration example

## 5. Provider Connection Pooling + mTLS (independent — can run in parallel with Phases 1-4)

- [ ] 5.1 Add `ConnectionPoolConfig` struct to `gateway-config/src/schema/core.rs` with `max_idle_per_host`, `max_idle_duration`, `max_connections` fields
- [ ] 5.2 Add `MtlsConfig` struct to `gateway-config/src/schema/core.rs` with `client_cert`, `client_key`, `ca_cert`, `verify` fields
- [ ] 5.3 Add `connection_pool: Option<ConnectionPoolConfig>` and `tls: Option<MtlsConfig>` to `ProviderConfig`
- [ ] 5.4 Update `gateway-core/src/providers/` to configure `reqwest::ClientBuilder` with connection pool settings
- [ ] 5.5 Update provider initialization to load client certificates for mTLS when configured
- [ ] 5.6 Add unit tests for connection pool and mTLS config schemas
- [ ] 5.7 Add integration test: provider uses connection pooling across requests
- [ ] 5.8 Add integration test: provider authenticates via mTLS
- [ ] 5.9 Update `config/example.yaml` with provider connection pool and mTLS examples

## 6. TLS for Outbound Webhooks (independent — can run in parallel with Phases 1-4)

- [ ] 6.1 Add `WebhookTlsConfig` struct to `gateway-config/src/schema/events.rs` with `verify`, `ca_cert` fields
- [ ] 6.2 Add `tls: Option<WebhookTlsConfig>` to webhook configuration
- [ ] 6.3 Update `gateway-events/src/webhook.rs` to configure `reqwest::ClientBuilder` with TLS settings
- [ ] 6.4 Add unit tests for webhook TLS config schema
- [ ] 6.5 Add integration test: webhook verifies server certificate
- [ ] 6.6 Add integration test: webhook uses custom CA certificate
- [ ] 6.7 Update `config/example.yaml` with webhook TLS configuration example

## 7. Connection Limits (independent — can run in parallel with Phases 1-4)

- [ ] 7.1 Add `ConnectionLimits` struct to `gateway-config/src/schema/core.rs` with `max_connections`, `max_connections_per_ip`, `max_concurrent_requests` fields
- [ ] 7.2 Add `limits: Option<ConnectionLimits>` to `ServerConfig`
- [ ] 7.3 Implement global connection limit middleware in `gateway-core/src/middleware/`
- [ ] 7.4 Implement per-IP connection limit tracking
- [ ] 7.5 Return `503 Service Unavailable` when limits exceeded
- [ ] 7.6 Add unit tests for connection limits config schema
- [ ] 7.7 Add integration test: gateway rejects connections when global limit exceeded
- [ ] 7.8 Add integration test: gateway rejects connections when per-IP limit exceeded
- [ ] 7.9 Update `config/example.yaml` with connection limits configuration example

## 8. Verification (after all above)

- [ ] 8.1 Run `mise run check` (fmt + lint + test) — all tests pass
- [ ] 8.2 Run `cargo clippy --workspace -- -D warnings` — no warnings
- [ ] 8.3 Run `cargo fmt --check` — formatting clean
- [ ] 8.4 Smoke test: gateway starts with full TLS config and serves HTTPS
- [ ] 8.5 Smoke test: HTTP/2 and HTTP/3 connections work
- [ ] 8.6 Smoke test: provider connection pooling and mTLS work
- [ ] 8.7 Smoke test: connection limits reject excess connections
