## 1. Helm Chart

- [ ] 1.1 Create `helm/` chart skeleton (Chart.yaml, values.yaml, templates/) and verify `helm lint helm` passes
- [ ] 1.2 Implement Deployment template with `/health` + `/ready` probes, non-root security context, replica/resource/probe values, and verify `helm template` renders probes correctly
- [ ] 1.3 Implement Service template with named `http` port and verify rendered Service references the Deployment
- [ ] 1.4 Implement ConfigMap template emitting only chart-mapped variables and verify rendered ConfigMap contains no dead env vars (no GATEWAY_*/CACHE_* literals)
- [ ] 1.5 Implement Secret handling: render from `gateway.secrets.providerApiKeys` or reference `gateway.existingSecret`, and verify validation fails when neither is set (no placeholders ship)
- [ ] 1.6 Implement optional HPA template behind `hpa.enabled` value and verify `hpa.enabled: false` renders nothing
- [ ] 1.7 Implement optional Gateway API ingress (`GatewayClass`/`Gateway`/`HTTPRoute`) behind `ingress.enabled` with configurable `controllerName`/hostname/port, and verify disabled renders nothing

## 2. Smoke Test

- [ ] 2.1 Write `scripts/k8s-smoke.sh`: kind create, build gateway + mock-provider images, kind load, helm install with overlay values, wait for `/ready`, curl `/health` + `/ready` + `/v1/chat/completions`, teardown
- [ ] 2.2 Author `k8s-smoke.values.yaml` overlay pointing providers at mock-provider service URL with dummy keys and `ingress.enabled: false`, `hpa.enabled: false`
- [ ] 2.3 Verify smoke script passes end-to-end locally with no internet (mock-provider answers /health and /ready probes)
- [ ] 2.4 Add `--ci` flag (non-interactive, teardown on failure) and verify exit codes report failures correctly

## 3. CI Wiring

- [ ] 3.1 Add `k8s-smoke` job to `.github/workflows/ci.yml` (install kind + helm, build images, run script with `--ci`) and verify it passes on a PR
- [ ] 3.2 If kind-on-CI proves flaky, move smoke to scheduled job and record decision in design.md (allowed deviation only with evidence)

## 4. Cutover

- [ ] 4.1 Delete `k8s/` kompose manifests and verify nothing in repo/CI/docs references them (grep for `k8s/` and manifest names)
- [ ] 4.2 Update README/RUNBOOK deployment section to document `helm install ./helm`, values reference, and smoke-test usage
- [ ] 4.3 Release note the manifest removal and the chart's existence

## 5. Validation

- [ ] 5.1 Run `helm lint helm` and `helm template helm --validate` and confirm no errors
- [ ] 5.2 Run `scripts/k8s-smoke.sh` fresh on a clean kind cluster and confirm all assertions green
- [ ] 5.3 Run `cargo test --workspace` and `mise run check` to confirm no Rust regressions (code was untouched)