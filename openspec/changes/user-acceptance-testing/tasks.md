## 1. Test Case Schema & Registry

- [ ] 1.1 Define YAML schema for test cases (id, name, description, category, workflow, expected_outcomes, validation) with JSON Schema validation. Verify: `gateway-cli uat --validate` reports errors for malformed YAML.
- [ ] 1.2 Create `tests/uat/cases/` directory structure with `core/`, `auth/`, `routing/`, `observability/`, `error-handling/`, `custom/` subdirectories. Verify: directory tree exists and runner discovers cases in all subdirectories.
- [ ] 1.3 Implement test case YAML parser in `gateway-cli` (serde_yaml + validation). Verify: parser rejects invalid YAML, accepts valid YAML, and deserializes into a typed `TestCase` struct.
- [ ] 1.4 Implement example data substitution: resolve `${example.name}` references in workflow `inputs` and `target` fields. Verify: runner substitutes example values correctly and reports clear error for missing references.

## 2. UAT Runner

- [ ] 2.1 Implement `gateway-cli uat` subcommand with clap. Flags: `--category <name>`, `--id <id>`, `--config <path>`, `--verbose`. Verify: `gateway-cli uat --help` shows all flags.
- [ ] 2.2 Implement test case discovery: scan `tests/uat/cases/` recursively, filter by category/id. Verify: runner discovers all YAML files and respects filters.
- [ ] 2.3 Implement workflow step executor: process ordered steps (`configure`, `request`, `observe`, `assert`) against a running gateway instance. Verify: executor runs a basic `request` step and captures the response.
- [ ] 2.4 Implement outcome validation: check `http_status`, `response_body`, `metric_exists`, `log_entry`, `trace_span` against gateway observability APIs. Verify: validation correctly reports pass/fail for each outcome type.
- [ ] 2.5 Implement result reporter: produce pass/fail summary, per-case details, and exit code (0 = all pass, 1 = any fail). Verify: reporter prints summary and returns correct exit code.

## 3. Initial Test Cases

- [ ] 3.1 Create `uat-001` case: basic chat completion (core category). Verify: runner executes it against a mock provider and reports pass.
- [ ] 3.2 Create `uat-002` case: streaming chat completion (core category). Verify: runner validates SSE chunk sequence and [DONE] marker.
- [ ] 3.3 Create `uat-003` case: API key required (auth category). Verify: runner validates 401 response on missing key.
- [ ] 3.4 Create `uat-004` case: model routing (routing category). Verify: runner validates request reaches correct provider based on model.
- [ ] 3.5 Create `uat-005` case: metrics emitted (observability category). Verify: runner validates `tributary_requests_total` metric exists after request.

## 4. Integration with Existing Infrastructure

- [ ] 4.1 Add `gateway-cli uat` to CI pipeline (GitHub Actions). Verify: CI runs UAT and blocks on failure.
- [ ] 4.2 Update `production-readiness` spec to include UAT as a launch gate requirement. Verify: spec reflects the new requirement.

## 5. Customer Contribution Model

- [ ] 5.1 Document how customers add custom test cases (README in `tests/uat/cases/custom/`). Verify: documentation exists and covers YAML schema, examples, and runner invocation.
- [ ] 5.2 Add a `uat-006` placeholder case in `custom/` as an example. Verify: runner discovers and executes the placeholder case.