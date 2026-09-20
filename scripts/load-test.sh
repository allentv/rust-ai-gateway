#!/usr/bin/env bash
set -euo pipefail

# load-test.sh — run k6 load test with Prometheus remote write
#
# Usage: ./scripts/load-test.sh <scenario> <target_url>
#   scenario:   constant-rate, ramp-up, spike
#   target_url: gateway URL (default: http://localhost:8080)
#
# Prerequisites: k6 installed, OTel Collector accepting remote write on :9090

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
LOAD_DIR="$REPO_ROOT/tests/load"

SCENARIO="${1:-constant-rate}"
TARGET_URL="${2:-http://localhost:8080}"
REMOTE_WRITE_URL="${PROMETHEUS_REMOTE_WRITE:-http://localhost:9091/api/v1/write}"

log() { echo "==> $*"; }
die() { echo "ERROR: $*" >&2; exit 1; }

command -v k6 &>/dev/null || die "k6 is required but not found. Install: https://grafana.com/docs/k6/latest/set-up/install-k6/"

SCENARIO_FILE="$LOAD_DIR/${SCENARIO}.js"
[[ -f "$SCENARIO_FILE" ]] || die "Unknown scenario: $SCENARIO. Available: $(ls "$LOAD_DIR"/*.js 2>/dev/null | xargs -I{} basename {} .js | tr '\n' ' ')"

log "Running scenario: $SCENARIO"
log "Target: $TARGET_URL"
log "Remote write: $REMOTE_WRITE_URL"

k6 run \
    --out "prometheus-remote-write=$REMOTE_WRITE_URL" \
    -e "TARGET_URL=$TARGET_URL" \
    "$SCENARIO_FILE"

log "Load test complete. Check Grafana for results."
