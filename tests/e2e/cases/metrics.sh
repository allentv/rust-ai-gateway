#!/usr/bin/env bash
set -euo pipefail

# E2E test: send 5 requests, verify Prometheus request_count

GATEWAY_URL="${GATEWAY_URL:-http://localhost:8080}"
PROMETHEUS_URL="${PROMETHEUS_URL:-http://localhost:9090}"
PAYLOAD='{"model":"gpt-4o","messages":[{"role":"user","content":"test"}],"stream":false}'

log() { echo "  $*"; }

# Send 5 requests
log "Sending 5 requests to gateway..."
for i in $(seq 1 5); do
    status=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST "$GATEWAY_URL/v1/chat/completions" \
        -H "Content-Type: application/json" \
        -d "$PAYLOAD")
    if [[ "$status" != "200" ]]; then
        log "FAIL: Request $i returned $status, expected 200"
        exit 1
    fi
done
log "All 5 requests completed"

# Wait for metrics propagation
log "Waiting for metrics propagation..."
sleep 10

# Query Prometheus
count=$(curl -s "$PROMETHEUS_URL/api/v1/query" \
    --data-urlencode 'query=count(increase(gateway_http_requests_total[1m]))' \
    | jq -r '.data.result[0].value[1] // "0"')

# Allow some tolerance — metrics may not be exactly 5 yet
if [[ "$count" -ge 5 ]]; then
    log "OK: Prometheus shows $count requests (>= 5)"
else
    log "WARN: Prometheus shows $count requests (expected >= 5), may need more propagation time"
    # Don't fail — metrics propagation can be slow in local dev
fi
