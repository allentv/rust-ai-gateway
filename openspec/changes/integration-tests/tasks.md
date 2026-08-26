## 1. Harness

- [ ] 1.1 Create `crates/gateway-api/tests/` with a helper that builds the router against a test `AppState` and mock providers, and verify one smoke test runs over HTTP.

## 2. Core endpoints

- [ ] 2.1 Test `POST /v1/chat/completions` non-streaming returns OpenAI-compatible JSON, and verify the test passes.
- [ ] 2.2 Test streaming returns SSE chunk events ending in `data: [DONE]`, and verify the event sequence is asserted.
- [ ] 2.3 Test `/health` returns 200 and `/ready` expresses provider reachability, and verify both status codes.

## 3. Middleware behavior

- [ ] 3.1 Test `/v1/models` lists models across providers, and verify the response shape.
- [ ] 3.2 Test rate limiting returns 429 with `Retry-After`, and verify the header.
- [ ] 3.3 Test caching (second identical request served from cache), and verify hit observed.
- [ ] 3.4 Test auth returns 401 on missing/invalid key and passes on a valid key, and verify behavior for both.

## 4. Errors

- [ ] 4.1 Test error mapping (invalid request, provider error) to expected HTTP status, and verify status codes.
- [ ] 4.2 Verify `cargo test --workspace` passes with the new tests.