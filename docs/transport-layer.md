# Transport Layer Reference

Reference material for the gateway's transport layer: configuration example, protocol support, and implementation notes. Behavioral requirements live in the [transport-layer spec](../openspec/specs/transport-layer/spec.md).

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