## 1. Key extraction

- [ ] 1.1 Expose the validated API key from the auth middleware so the rate limiter can key on it, and verify it is available in the pipeline.

## 2. Per-key limiting

- [ ] 2.1 Add a per-key governor limiter in `rate_limit_layer.rs` built from `AuthConfig.rate_limit`, applied keyed off the bearer token, and verify a key exceeding its limit gets `GatewayError::RateLimitExceeded`.
- [ ] 2.2 Ensure per-key and per-provider checks both run; a key in the open mode (empty `api_keys`) is not rate limited, and verify with tests.
- [ ] 2.3 Return `429 Too Many Requests` with `Retry-After` for key-limited HTTP requests, and verify the header test passes.

## 3. Wiring

- [ ] 3.1 Construct the per-key limiter from config in `crates/gateway-api` and thread it through AppState, and verify the router builds with the key limiter attached.
- [ ] 3.2 Add integration coverage that an over-limit key is rejected while other keys are unaffected, and verify `cargo test --workspace` passes.