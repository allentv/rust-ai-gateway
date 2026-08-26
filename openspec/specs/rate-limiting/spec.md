# Rate Limiting

## Purpose
Enforce configurable rate limits per provider and per API key using token bucket semantics, rejecting excess traffic with 429 responses.

## Requirements

### Requirement: Per-provider rate limiting
- The gateway MUST rate limit requests per provider using the `governor` token bucket limiter.
- Limits MUST come from `ProviderConfig.rate_limit` (`requests_per_minute`, `tokens_per_minute`).
- Providers without a rate limit config MUST be unlimited.
- Exceeding the limit MUST return `GatewayError::RateLimitExceeded`.

#### Scenario: Provider within limit
- **WHEN** a provider configured with a rate limit receives a request within the window
- **THEN** the limiter allows the request

#### Scenario: Provider exceeds limit
- **WHEN** a provider receives more requests than its configured limit
- **THEN** the limiter returns `GatewayError::RateLimitExceeded`

#### Scenario: Unlimited provider
- **WHEN** a provider has no rate limit configured
- **THEN** all requests are allowed

### Requirement: Per-key rate limiting
- The gateway MUST support rate limiting per API key in addition to per-provider limiting.

#### Scenario: Key exceeds its limit
- **WHEN** an API key exceeds its configured per-key limit
- **THEN** further requests from that key are rejected

### Requirement: HTTP 429 responses with Retry-After
- Middleware MUST reject rate-limited HTTP requests with `429 Too Many Requests` including a `Retry-After` header.

#### Scenario: HTTP request rate limited
- **WHEN** an incoming request exceeds the rate limit
- **THEN** the middleware responds 429 with a Retry-After header

### Requirement: Tower middleware integration
- The rate limiter MUST be exposed as Tower `Service`/`Layer` types (`RateLimitMiddleware`, `RateLimitLayer`) wired into the axum pipeline.

#### Scenario: Rate limit layer in pipeline
- **WHEN** the axum router includes the rate limit layer
- **THEN** requests pass through per-provider and per-key checks before reaching handlers