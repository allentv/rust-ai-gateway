#!/bin/sh
# Run all benchmarks sequentially
# Usage: docker compose -f docker-compose.bench.yml run --rm bench-runner sh /bench/run-all.sh

set -e

RESULTS_DIR="/bench/results/$(date +%Y%m%d-%H%M%S)"
mkdir -p "$RESULTS_DIR"

echo "=== Tributary Gateway Benchmark Suite ==="
echo "Results directory: $RESULTS_DIR"
echo ""

echo "--- Streaming Latency Benchmark ---"
sh /bench/bench-streaming.sh 2>&1 | tee "$RESULTS_DIR/streaming.log"
echo ""

echo "--- Throughput Benchmark ---"
sh /bench/bench-throughput.sh 2>&1 | tee "$RESULTS_DIR/throughput.log"
echo ""

echo "--- Memory Benchmark ---"
sh /bench/bench-memory.sh 2>&1 | tee "$RESULTS_DIR/memory.log"
echo ""

echo "--- Cold Start Benchmark ---"
sh /bench/bench-startup.sh 2>&1 | tee "$RESULTS_DIR/startup.log"
echo ""

echo "=== All benchmarks complete ==="
echo "Results saved to: $RESULTS_DIR"
