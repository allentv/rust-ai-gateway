#!/bin/sh
# Memory footprint benchmark
# Measures RSS memory at idle and under load
# Usage: docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-memory.sh

set -e

# We need to measure memory from inside the gateway container
# This script runs in the bench-runner container and queries the gateway
# For memory, we'll use the host's /proc if available, or report from oha's connection stats

GATEWAY_URL="http://gateway:8080/v1/chat/completions"
PAYLOAD='{"model":"gpt-4","messages":[{"role":"user","content":"Hello"}],"stream":false}'

# Install tools
if ! command -v oha >/dev/null 2>&1; then
    echo "Installing oha..."
    apk add --no-cache curl
    OHA_VERSION="1.7.0"
    curl -sL "https://github.com/hatoo/oha/releases/download/v${OHA_VERSION}/oha-linux-amd64" -o /usr/local/bin/oha
    chmod +x /usr/local/bin/oha
fi

echo "=== Memory Footprint Benchmark ==="
echo ""
echo "NOTE: Memory is measured from the gateway container."
echo "To get accurate RSS, run this on the host with:"
echo "  watch -n 1 'docker stats --no-stream gateway'"
echo ""

for CONCURRENCY in 100 500 1000; do
    echo "--- Concurrency: $CONCURRENCY ---"

    # Run load for 10 seconds and collect stats
    echo "Starting load test (${CONCURRENCY} connections, 10s duration)..."

    # Run oha in background
    oha \
        -c "$CONCURRENCY" \
        -z 10s \
        -m POST \
        -T "application/json" \
        -H "Authorization: Bearer bench-key" \
        -d "$PAYLOAD" \
        --json \
        "$GATEWAY_URL" > /tmp/oha-result.json 2>/dev/null &

    OHA_PID=$!

    # Sample memory during load
    echo "Sampling memory..."
    SAMPLES=""
    for i in $(seq 1 5); do
        sleep 2
        # Get memory from docker stats if available
        MEM=$(docker stats --no-stream --format "{{.MemUsage}}" gateway 2>/dev/null | head -1 || echo "N/A")
        SAMPLES="$SAMPLES $MEM"
        echo "  Sample $i: $MEM"
    done

    wait $OHA_PID 2>/dev/null || true

    # Parse oha results
    if [ -f /tmp/oha-result.json ]; then
        echo "Results:"
        jq '{
            concurrency: .requests.actualConcurrency,
            rps: .rpsMean,
            total_requests: .requests.total,
            success_rate: (.requests.successful / .requests.total * 100 | . * 100 | round / 100)
        }' /tmp/oha-result.json
    fi

    echo "Memory samples:$SAMPLES"
    echo ""
done

echo "=== Memory Footprint Benchmark Complete ==="
echo ""
echo "For detailed memory analysis, run on the host:"
echo "  docker stats --no-stream gateway"
echo "  # Or for detailed RSS:"
echo "  docker exec gateway cat /proc/1/status | grep VmRSS"
