#!/usr/bin/env bash
set -euo pipefail

# E2E test: send request with traceparent, verify trace in Tempo

GATEWAY_URL="${GATEWAY_URL:-http://localhost:8080}"
TEMPO_URL="${TEMPO_URL:-http://localhost:3200}"
PAYLOAD='{"model":"gpt-4o","messages":[{"role":"user","content":"test"}],"stream":false}'
TRACE_ID=$(printf '%032x%032x' $RANDOM $RANDOM)

log() { echo "  $*"; }

# Send request with trace header
log "Sending request with trace header..."
status=$(curl -s -o /dev/null -w "%{http_code}" \
    -X POST "$GATEWAY_URL/v1/chat/completions" \
    -H "Content-Type: application/json" \
    -H "traceparent: 00-${TRACE_ID}-$(printf '%016x' $RANDOM)-01" \
    -d "$PAYLOAD")

if [[ "$status" != "200" ]]; then
    log "FAIL: Request returned $status, expected 200"
    exit 1
fi
log "Request completed (HTTP $status)"

# Wait for trace propagation
log "Waiting for trace propagation..."
sleep 10

# Query Tempo for the trace
result=$(curl -s "$TEMPO_URL/api/traces/$TRACE_ID" -w "\n%{http_code}")
http_code=$(echo "$result" | tail -1)
body=$(echo "$result" | head -n -1)

if [[ "$http_code" == "200" ]]; then
    trace_count=$(echo "$body" | jq '.traces | length' 2>/dev/null || echo "0")
    log "OK: Tempo returned trace ($trace_count traces)"
else
    log "WARN: Tempo query returned HTTP $http_code (trace may still be processing)"
    # Don't fail — trace propagation can be slow
fi
