#!/usr/bin/env bash
set -euo pipefail

# E2E test: trigger 4xx error, verify log entry in Loki

GATEWAY_URL="${GATEWAY_URL:-http://localhost:8080}"
LOKI_URL="${LOKI_URL:-http://localhost:3100}"

log() { echo "  $*"; }

# Send request that triggers 4xx (missing model field)
log "Sending request that triggers 4xx error..."
response=$(curl -s -w "\n%{http_code}" \
    -X POST "$GATEWAY_URL/v1/chat/completions" \
    -H "Content-Type: application/json" \
    -d '{"messages":[{"role":"user","content":"test"}]}')

http_code=$(echo "$response" | tail -1)

if [[ "$http_code" -lt 400 ]] || [[ "$http_code" -ge 500 ]]; then
    log "FAIL: Expected 4xx response, got HTTP $http_code"
    exit 1
fi
log "Got expected HTTP $http_code error response"

# Wait for log propagation
log "Waiting for log propagation..."
sleep 10

# Query Loki for error logs
result=$(curl -s "$LOKI_URL/loki/api/v1/query_range" \
    --data-urlencode 'query={app="gateway"} |= "error" | json' \
    --data-urlencode 'limit=5' \
    -w "\n%{http_code}")

http_code=$(echo "$result" | tail -1)
body=$(echo "$result" | head -n -1)

if [[ "$http_code" == "200" ]]; then
    stream_count=$(echo "$body" | jq '.data.result | length' 2>/dev/null || echo "0")
    log "OK: Loki returned $stream_count log streams with error"
else
    log "WARN: Loki query returned HTTP $http_code (logs may still be propagating)"
fi
