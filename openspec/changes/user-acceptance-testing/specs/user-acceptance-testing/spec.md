## Purpose

Define a flexible, YAML-driven user acceptance testing framework that captures real-world customer workflows as repeatable test cases. Test cases describe *what* a user expects, not *how* the gateway achieves it, so new scenarios can be added by editing YAML without code changes.

## ADDED Requirements

### Requirement: Test case registry
- The gateway MUST maintain a YAML-based test case registry at `tests/uat/cases/`.
- Each test case file MUST contain: `id`, `name`, `description`, `category`, `workflow` (ordered steps), `expected_outcomes`, and `validation` (how to verify).
- Test cases MUST be decoupled from implementation — they describe user-observable behavior only.
- New test cases MUST be addable by editing YAML files with no code changes required.

#### Scenario: Add new test case
- **WHEN** a new YAML file is added to `tests/uat/cases/`
- **THEN** the UAT runner discovers and executes it without code changes

#### Scenario: Test case structure valid
- **WHEN** a test case YAML is loaded
- **THEN** it contains all required fields (`id`, `name`, `description`, `category`, `workflow`, `expected_outcomes`, `validation`)

### Requirement: Example data
- Test cases MUST support an optional `examples` section for reusable fixture data.
- Examples MUST be referenceable from workflow steps via `${example.name}` syntax.
- Examples MUST support string, number, boolean, object, and array types.
- The `examples` section MUST be optional — test cases with inline data in `inputs` work without examples.

#### Scenario: Example data referenced in workflow
- **WHEN** a workflow step uses `${example.api_key}` in its inputs
- **THEN** the runner substitutes the value from the `examples` section before execution

#### Scenario: Example data with inline fallback
- **WHEN** a workflow step has both `inputs` and references an example
- **THEN** inline values take precedence over example values

#### Scenario: Missing example reference
- **WHEN** a workflow step references `${example.nonexistent}`
- **THEN** the runner reports a clear error and skips the test case

### Requirement: Workflow steps
- Each test case workflow MUST be an ordered list of steps.
- Each step MUST specify: `action` (what the user does), `target` (which endpoint/component), and `inputs` (request data).
- Steps MUST support the following action types: `configure`, `request`, `observe`, `assert`.
- Steps MAY reference example data via `${example.name}` syntax in any `inputs` field.

#### Scenario: Workflow step execution
- **WHEN** the UAT runner processes a workflow step
- **THEN** the action is executed against the target with the provided inputs (after example substitution)

#### Scenario: Step dependency chain
- **WHEN** a workflow has multiple steps
- **THEN** steps execute in order, and later steps can reference outputs from earlier steps via `${step.N.output_field}` syntax

### Requirement: Outcome validation
- Each test case MUST define expected outcomes that can be validated against observability data.
- Outcomes MUST support: `http_status`, `response_body`, `metric_exists`, `log_entry`, `trace_span`.
- Validation MUST query the existing observability stack (metrics, logs, traces) — not internal state.

#### Scenario: HTTP status validation
- **WHEN** a test case expects `http_status: 200`
- **THEN** the runner verifies the gateway returned status 200 for that request

#### Scenario: Metric existence validation
- **WHEN** a test case expects `metric_exists: tributary_requests_total`
- **THEN** the runner verifies the metric was emitted during the workflow

### Requirement: Test categories
- Test cases MUST be organized by category: `core`, `auth`, `routing`, `observability`, `error-handling`, `custom`.
- The `custom` category is reserved for customer-contributed real-world scenarios.
- Categories MUST be extensible — adding a new category requires no code changes.

#### Scenario: Custom category test case
- **WHEN** a customer contributes a real-world scenario
- **THEN** it is placed in `tests/uat/cases/custom/` and executed alongside built-in cases

### Requirement: UAT runner
- The gateway MUST ship a UAT runner binary (or subcommand) that: discovers test cases, executes workflows, validates outcomes, and produces a pass/fail report.
- The runner MUST be runnable locally and in CI.
- The runner MUST support filtering by category (`--category auth`) and by test ID (`--id uat-001`).

#### Scenario: Run all UAT cases
- **WHEN** `gateway-uat` is invoked with no filters
- **THEN** all test cases are executed and a summary report is produced

#### Scenario: Run filtered UAT cases
- **WHEN** `gateway-uat --category auth` is invoked
- **THEN** only test cases in the `auth` category are executed

### Requirement: Customer scenario contribution
- Customers MUST be able to contribute test cases by adding YAML files to a designated directory.
- Contributed test cases MUST follow the same schema as built-in cases.
- The UAT runner MUST discover contributed cases automatically on next run.

#### Scenario: Customer adds test case
- **WHEN** a customer adds a YAML file to `tests/uat/cases/custom/`
- **THEN** the UAT runner includes it in the next run without code changes

### Requirement: Production readiness gate
- The gateway MUST NOT ship a release until all built-in UAT test cases pass.
- UAT results MUST be included in the release validation report.

#### Scenario: Release blocked by UAT failure
- **WHEN** any built-in UAT test case fails
- **THEN** the release process is blocked until the failure is resolved
