#!/bin/sh
# Streaming latency benchmark
# Measures time-to-first-token and per-token delivery through the gateway
# Usage: docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/bench-streaming.sh

set -e

GATEWAY_URL="http://gateway:8080/v1/chat/completions"
PAYLOAD='{"model":"gpt-4","messages":[{"role":"user","content":"Hello, tell me a long story about the history of computing."}],"stream":true}'

# Install oha if not present
if ! command -v oha >/dev/null 2>&1; then
    echo "Installing oha..."
    apk add --no-cache curl
    OHA_VERSION="1.7.0"
    curl -sL "https://github.com/hatoo/oha/releases/download/v${OHA_VERSION}/oha-linux-amd64" -o /usr/local/bin/oha
    chmod +x /usr/local/bin/oha
fi

echo "=== Streaming Latency Benchmark ==="
echo "Gateway: $GATEWAY_URL"
echo "Payload: streaming chat completion"
echo ""

for CONCURRENCY in 1 10 50 100; do
    echo "--- Concurrency: $CONCURRENCY ---"
    oha \
        -c "$CONCURRENCY" \
        --latency-correction \
        -z 10s \
        -m POST \
        -T "application/json" \
        -H "Authorization: Bearer bench-key" \
        -d "$PAYLOAD" \
        --json \
        "$GATEWAY_URL" | \
        jq '{
            concurrency: .requests.actualConcurrency,
            rps: .rpsMean,
            latency: {
                mean_ms: (.latencyAverage / 1000000 | . * 100 | round / 100),
                p50_ms: (.latencyDistribution["50"] / 1000000 | . * 100 | round / 100),
                p95_ms: (.latencyDistribution["95"] / 1000000 | . * 100 | round / 100),
                p99_ms: (.latencyDistribution["99"] / 1000000 | . * 100 | round / 100),
                p999_ms: (.latencyDistribution["99.9"] / 1000000 | . * 100 | round / 100)
            },
            total_requests: .requests.total,
            success_rate: (.requests.successful / .requests.total * 100 | . * 100 | round / 100)
        }'
    echo ""
done

echo "=== Streaming Latency Benchmark Complete ==="
