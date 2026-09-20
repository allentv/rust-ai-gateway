#!/usr/bin/env bash
set -euo pipefail

# E2E test runner — starts the stack, runs test cases, tears down
#
# Usage: ./tests/e2e/run.sh [--ci] [--skip-setup] [--skip-teardown]
#
# Options:
#   --ci            Non-interactive mode (exit 0/1, teardown on failure)
#   --skip-setup    Don't start the stack (assume it's already running)
#   --skip-teardown Don't tear down after tests

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
CASES_DIR="$SCRIPT_DIR/cases"

CI_MODE=false
SKIP_SETUP=false
SKIP_TEARDOWN=false
TESTS_RUN=0
TESTS_PASSED=0
TESTS_FAILED=0
FAILED_TESTS=()

log() { echo "==> $*"; }
pass() { echo "  ✓ $*"; }
fail() { echo "  ✗ $*"; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --ci) CI_MODE=true; shift ;;
        --skip-setup) SKIP_SETUP=true; shift ;;
        --skip-teardown) SKIP_TEARDOWN=true; shift ;;
        -h|--help)
            head -15 "$0" | tail -12
            exit 0
            ;;
        *) echo "Unknown option: $1" >&2; exit 1 ;;
    esac
done

# --- Stack management ---
start_stack() {
    log "Starting observability stack..."
    docker compose -f "$REPO_ROOT/docker-compose.observability.yml" up -d

    log "Waiting for services to be ready..."
    local max_wait=60
    local elapsed=0
    while [[ $elapsed -lt $max_wait ]]; do
        if docker compose -f "$REPO_ROOT/docker-compose.observability.yml" ps --format json 2>/dev/null | \
           python3 -c "import sys,json; services=[json.loads(l)['State'] for l in sys.stdin]; sys.exit(0 if all(s=='running' for s in services) else 1)" 2>/dev/null; then
            log "All services running"
            return 0
        fi
        sleep 2
        elapsed=$((elapsed + 2))
    done
    log "WARNING: Some services may not be ready after ${max_wait}s"
}

stop_stack() {
    log "Tearing down stack..."
    docker compose -f "$REPO_ROOT/docker-compose.observability.yml" down -v 2>/dev/null || true
}

# --- Test execution ---
run_test() {
    local test_name="$1"
    local test_file="$2"

    TESTS_RUN=$((TESTS_RUN + 1))
    log "Running: $test_name"

    if bash "$test_file"; then
        pass "$test_name"
        TESTS_PASSED=$((TESTS_PASSED + 1))
        return 0
    else
        fail "$test_name"
        TESTS_FAILED=$((TESTS_FAILED + 1))
        FAILED_TESTS+=("$test_name")
        return 1
    fi
}

# --- Main ---
trap 'if [[ "$SKIP_TEARDOWN" != "true" ]]; then stop_stack; fi' EXIT

if [[ "$SKIP_SETUP" != "true" ]]; then
    start_stack
fi

log ""
log "Running E2E test cases..."
log "---"

# Run all test cases
for test_file in "$CASES_DIR"/*.sh; do
    [[ -f "$test_file" ]] || continue
    test_name="$(basename "$test_file" .sh)"
    run_test "$test_name" "$test_file" || {
        if [[ "$CI_MODE" == "true" ]]; then
            log "CI mode: aborting on first failure"
            break
        fi
    }
done

# --- Results ---
log ""
log "---"
log "Results: $TESTS_PASSED/$TESTS_RUN passed, $TESTS_FAILED failed"

if [[ $TESTS_FAILED -gt 0 ]]; then
    log "Failed tests:"
    for t in "${FAILED_TESTS[@]}"; do
        log "  - $t"
    done
    exit 1
fi

log "All tests passed!"
exit 0
