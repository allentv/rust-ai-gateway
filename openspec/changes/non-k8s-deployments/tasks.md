## 1. PORT Override

- [ ] 1.1 Add `PORT` env override in `gateway-api/src/main.rs` listen-address resolution (override `config.server.port` when `PORT` is set/non-empty) and verify a build succeeds
- [ ] 1.2 Add unit test: `PORT=9000` overrides configured port 8080, and verify the test passes
- [ ] 1.3 Add unit test: no `PORT` env uses configured port, and verify the test passes

## 2. Lifecycle Contract Tests

- [ ] 2.1 Add/verify graceful-shutdown test (SIGTERM completes in-flight requests) in gateway-api tests and verify it passes
- [ ] 2.2 Add statelessness regression test: gateway starts with read-only config + remote telemetry storage and serves `/health` with no local file writes, and verify it passes

## 3. Static Instance Support

- [ ] 3.1 Add `packaging/ai-gateway.service` systemd unit (non-root user, Restart=on-failure, SIGTERM stop, config path, EnvironmentFile) and verify `systemd-analyze verify` passes on it
- [ ] 3.2 Document instance recipe: user creation, config layout, env injection, update = swap binary + restart, and verify the docs section covers non-root, restart, SIGTERM, and update steps

## 4. AWS + GCP Deployment Docs

- [ ] 4.1 Write ECS/Fargate deployment page: task-definition pattern (image, port mapping, Secrets Manager env injection, `/health` health check), and verify it references the `${VAR}` key pattern
- [ ] 4.2 Write Cloud Run deployment page: `gcloud run deploy` config, `PORT` injection, `/health` health check configuration, read-only FS + `/tmp` writability, SIGTERM grace; verify it references the `${VAR}` key pattern
- [ ] 4.3 Add Azure Container Apps "future target — same contract" note and verify it states no requirement changes are needed
- [ ] 4.4 Update deployment docs TOC (Docker | binary | Kubernetes | EC2/instance | ECS | Cloud Run) and verify links resolve

## 5. Verification

- [ ] 5.1 Run `cargo test --workspace` and `mise run check` and confirm all pass
- [ ] 5.2 Smoke: run the release binary with `PORT=9000` and verify `/health` answers on 9000, then SIGTERM shuts it down cleanly