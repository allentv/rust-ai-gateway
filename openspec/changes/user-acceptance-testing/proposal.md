## Why

No formal mechanism exists to validate that the gateway works correctly from a user's perspective. The `integration-tests` change covers API-level correctness, but real-world workflows (customer spins up gateway → creates API key → routes traffic → checks dashboards → hits rate limits) have no structured acceptance criteria. As customers adopt the gateway, their real-life scenarios need to be captured as repeatable test cases to prevent regressions and guide feature development.

## What Changes

- Add a UAT framework: a YAML-driven test case registry where each case describes a user workflow, expected outcomes, and validation steps.
- Test cases are decoupled from implementation — they describe *what* a user expects, not *how* the gateway achieves it.
- New test cases can be added by editing the YAML registry (no code changes required for scenario additions).
- Initial test cases cover the 5 core workflows identified from the existing specs.
- Validation uses the existing observability stack (metrics, logs, traces) to assert outcomes.

## Capabilities

### New Capabilities
- `user-acceptance-testing`: UAT framework — YAML test case registry, scenario runner, and outcome validation against observability APIs.

### Modified Capabilities
- `production-readiness`: Add UAT as a launch gate requirement (new requirement under the existing spec).
