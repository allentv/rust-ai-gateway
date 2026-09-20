#!/usr/bin/env bash
set -euo pipefail

# E2E test: health and readiness endpoints

GATEWAY_URL="${GATEWAY_URL:-http://localhost:8080}"

log() { echo "  $*"; }

# Test /health
status=$(curl -s -o /dev/null -w "%{http_code}" "$GATEWAY_URL/health")
if [[ "$status" != "200" ]]; then
    log "FAIL: /health returned $status, expected 200"
    exit 1
fi
log "OK: /health returned 200"

# Test /ready
status=$(curl -s -o /dev/null -w "%{http_code}" "$GATEWAY_URL/ready")
if [[ "$status" != "200" ]]; then
    log "FAIL: /ready returned $status, expected 200"
    exit 1
fi
log "OK: /ready returned 200"
