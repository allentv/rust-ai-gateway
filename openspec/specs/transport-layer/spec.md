# Transport Layer: HTTPS & HTTP/3 (QUIC)

## Purpose
Provide secure, high-performance transport for client-to-gateway and gateway-to-provider connections with TLS termination, certificate management, and HTTP/3 (QUIC) support.

---

## Requirements

### Requirement: HTTPS/TLS termination
- The gateway MUST support TLS termination for inbound connections.
- TLS 1.2 and 1.3 MUST be supported.
- The gateway MUST load certificates from file paths or environment variables.
- The gateway MUST support multiple certificates via SNI (Server Name Indication).

```yaml
server:
  tls:
    enabled: true
    cert_file: "/etc/gateway/tls/cert.pem"
    key_file: "/etc/gateway/tls/key.pem"
    
    # Optional: multiple certificates
    certificates:
      - domains: ["api.example.com", "api-internal.example.com"]
        cert_file: "/etc/gateway/tls/api.pem"
        key_file: "/etc/gateway/tls/api-key.pem"
      
      - domains: ["gateway.example.com"]
        cert_file: "/etc/gateway/tls/gateway.pem"
        key_file: "/etc/gateway/tls/gateway-key.pem"
```

#### Scenario: TLS termination enabled
- **WHEN** TLS is enabled with valid cert/key
- **THEN** the gateway serves HTTPS on the configured port

#### Scenario: TLS 1.3 enforced
- **WHEN** a client connects with TLS 1.2
- **THEN** the connection is upgraded to TLS 1.3 or rejected if not supported

#### Scenario: SNI certificate selection
- **WHEN** a client connects with SNI hostname
- **THEN** the gateway selects the matching certificate

### Requirement: Automatic certificate management (Let's Encrypt)
- The gateway MUST support automatic certificate provisioning via ACME (Let's Encrypt).
- Certificates MUST be renewed automatically before expiry.
- HTTP-01 and TLS-ALPN-01 challenges MUST be supported.

```yaml
server:
  tls:
    enabled: true
    acme:
      enabled: true
      email: "admin@example.com"
      domains:
        - "api.example.com"
        - "gateway.example.com"
      storage: "/etc/gateway/acme"
      challenge: "http-01"  # http-01 | tls-alpn-01
```

#### Scenario: ACME certificate provisioning
- **WHEN** ACME is enabled with valid email and domains
- **THEN** certificates are automatically provisioned from Let's Encrypt

#### Scenario: Certificate renewal
- **WHEN** certificate approaches expiry (30 days)
- **THEN** the gateway automatically renews the certificate

### Requirement: mTLS for provider connections
- The gateway MUST support mutual TLS (mTLS) for outbound connections to providers.
- Client certificates MUST be configurable per provider.
- Certificate verification MUST be configurable (strict, skip verification).

```yaml
providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    tls:
      client_cert: "/etc/gateway/client-cert.pem"
      client_key: "/etc/gateway/client-key.pem"
      ca_cert: "/etc/gateway/ca.pem"
      verify: true  # false = skip verification (dev only)
```

#### Scenario: mTLS with provider
- **WHEN** provider is configured with client certificate
- **THEN** the gateway presents the certificate during TLS handshake

#### Scenario: Skip verification (development)
- **WHEN** verify is set to false
- **THEN** the gateway skips certificate verification (dev only)

### Requirement: HTTP/3 (QUIC) support
- The gateway MUST support HTTP/3 (QUIC) for inbound connections.
- HTTP/3 MUST be configurable alongside HTTP/2.
- HTTP/3 MUST use TLS 1.3 (required by QUIC).
- 0-RTT connection establishment MUST be supported.

```yaml
server:
  http3:
    enabled: true
    port: 8443  # UDP port for QUIC
    max_idle_timeout: 30s
    max_concurrent_streams: 100
    initial_max_data: 1048576  # 1MB
    initial_max_stream_data: 262144  # 256KB
```

#### Scenario: HTTP/3 enabled
- **WHEN** HTTP/3 is enabled
- **THEN** the gateway accepts QUIC connections on the configured UDP port

#### Scenario: HTTP/3 fallback to HTTP/2
- **WHEN** a client doesn't support HTTP/3
- **THEN** the connection falls back to HTTP/2 or HTTP/1.1

#### Scenario: 0-RTT connection
- **WHEN** a client reconnects with 0-RTT data
- **THEN** the connection is established without additional round trips

### Requirement: HTTP/2 support
- The gateway MUST support HTTP/2 for inbound connections.
- HTTP/2 MUST be configurable.
- Server Push MUST be disabled (not useful for API traffic).

```yaml
server:
  http2:
    enabled: true
    max_concurrent_streams: 100
    initial_window_size: 1048576  # 1MB
```

#### Scenario: HTTP/2 enabled
- **WHEN** HTTP/2 is enabled
- **THEN** the gateway accepts HTTP/2 connections via ALPN h2

### Requirement: Provider connection pooling
- The gateway MUST maintain connection pools to providers.
- Connection pools MUST support HTTP/2 multiplexing.
- Connection pool size MUST be configurable per provider.
- Idle connections MUST be reused and cleaned up.

```yaml
providers:
  openai:
    connection_pool:
      max_idle_per_host: 10
      max_idle_duration: 90s
      max_connections: 100
```

#### Scenario: Connection pooling
- **WHEN** multiple requests are sent to the same provider
- **THEN** connections are reused from the pool

#### Scenario: Connection cleanup
- **WHEN** idle connections exceed max_idle_duration
- **THEN** they are closed and removed from the pool

### Requirement: TLS for outbound webhook connections
- The gateway MUST use TLS for all outbound webhook connections.
- Webhook TLS verification MUST be configurable.
- Custom CA certificates MUST be supported for webhooks.

```yaml
event_api:
  webhooks:
    - name: "audit"
      url: "https://audit.example.com/events"
      tls:
        verify: true
        ca_cert: "/etc/gateway/webhook-ca.pem"
```

#### Scenario: Webhook TLS verification
- **WHEN** a webhook URL uses HTTPS
- **THEN** the gateway verifies the server certificate

#### Scenario: Custom CA for webhooks
- **WHEN** a custom CA certificate is configured
- **THEN** the gateway uses it to verify webhook server certificates

### Requirement: Protocol negotiation
- The gateway MUST support ALPN (Application-Layer Protocol Negotiation).
- Supported protocols: h3 (HTTP/3), h2 (HTTP/2), http/1.1.
- Protocol selection MUST be automatic based on client capabilities.

#### Scenario: ALPN negotiation
- **WHEN** a client connects with ALPN
- **THEN** the gateway selects the best supported protocol

### Requirement: Connection limits
- The gateway MUST support configurable connection limits.
- Limits MUST be configurable globally and per-IP.
- Excess connections MUST be rejected with 503 Service Unavailable.

```yaml
server:
  limits:
    max_connections: 10000
    max_connections_per_ip: 100
    max_concurrent_requests: 1000
```

#### Scenario: Global connection limit
- **WHEN** total connections exceed max_connections
- **THEN** new connections are rejected with 503

#### Scenario: Per-IP connection limit
- **WHEN** a single IP exceeds max_connections_per_ip
- **THEN** new connections from that IP are rejected

---

## Configuration Example

```yaml
server:
  host: "0.0.0.0"
  port: 8080
  
  # TLS/HTTPS
  tls:
    enabled: true
    cert_file: "/etc/gateway/tls/cert.pem"
    key_file: "/etc/gateway/tls/key.pem"
    
    # Or use ACME
    acme:
      enabled: false
      email: "admin@example.com"
      domains: ["api.example.com"]
  
  # HTTP/2
  http2:
    enabled: true
    max_concurrent_streams: 100
  
  # HTTP/3 (QUIC)
  http3:
    enabled: true
    port: 8443
    max_idle_timeout: 30s
  
  # Connection limits
  limits:
    max_connections: 10000
    max_connections_per_ip: 100
    max_concurrent_requests: 1000

providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    tls:
      verify: true
    connection_pool:
      max_idle_per_host: 10
      max_connections: 100
```

---

## Supported Protocols Summary

| Protocol | Inbound | Outbound | Notes |
|----------|---------|----------|-------|
| HTTP/1.1 | ✅ | ✅ | Baseline |
| HTTP/2 | ✅ | ✅ | Multiplexing |
| HTTP/3 (QUIC) | ✅ | ❌ | UDP-based, 0-RTT |
| TLS 1.2 | ✅ | ✅ | Legacy support |
| TLS 1.3 | ✅ | ✅ | Required for HTTP/3 |
| mTLS | ✅ | ✅ | Provider auth |
| ACME | ✅ | N/A | Auto certs |

---

## Implementation Notes

### Rust Crates

| Crate | Purpose |
|-------|---------|
| `rustls` | TLS implementation (memory-safe) |
| `quinn` | QUIC/HTTP3 implementation |
| `axum-server` | TLS serving for axum |
| `acme-middleware` | Let's Encrypt integration |
| `hyper-util` | HTTP/2 client |
| `reqwest` | Outbound HTTP (supports HTTP/2) |

### Performance Considerations

1. **0-RTT (HTTP/3)** - Reconnect without handshake delay
2. **Connection reuse** - HTTP/2 multiplexing reduces connections
3. **TLS offload** - Consider hardware acceleration for high throughput
4. **Certificate caching** - Cache ACME certificates in memory

### Security Considerations

1. **TLS 1.3 only for HTTP/3** - QUIC requires TLS 1.3
2. **Certificate rotation** - Automatic rotation via ACME
3. **mTLS for providers** - Strong authentication for API calls
4. **HSTS headers** - Enable HTTP Strict Transport Security
