#!/bin/sh
# Cold start benchmark
# Measures time from process start to first request served
# Usage: docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-startup.sh

set -e

echo "=== Cold Start Benchmark ==="
echo ""
echo "Measuring time from gateway start to first successful health check."
echo ""

# Stop existing gateway
docker compose -f docker-compose.bench.yml stop gateway 2>/dev/null || true
sleep 1

echo "--- Default config startup ---"
START_TIME=$(date +%s%N)
docker compose -f docker-compose.bench.yml start gateway 2>/dev/null

# Wait for health check
MAX_WAIT=30
ELAPSED=0
while [ $ELAPSED -lt $MAX_WAIT ]; do
    sleep 0.1
    ELAPSED=$((ELAPSED + 1))
    if curl -sf http://localhost:8080/health >/dev/null 2>&1; then
        END_TIME=$(date +%s%N)
        TOTAL_MS=$(( (END_TIME - START_TIME) / 1000000 ))
        echo "Startup time: ${TOTAL_MS}ms"
        break
    fi
done

if [ $ELAPSED -ge $MAX_WAIT ]; then
    echo "ERROR: Gateway failed to start within ${MAX_WAIT}s"
fi

# Run a few requests to verify
echo ""
echo "Verifying with test requests..."
for i in 1 2 3; do
    STATUS=$(curl -sf -o /dev/null -w "%{http_code}" \
        -X POST http://localhost:8080/v1/chat/completions \
        -H "Content-Type: application/json" \
        -H "Authorization: Bearer bench-key" \
        -d '{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}]}')
    echo "  Request $i: HTTP $STATUS"
done

echo ""
echo "=== Cold Start Benchmark Complete ==="
