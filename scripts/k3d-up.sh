#!/usr/bin/env bash
set -euo pipefail

# k3d-up.sh — create a local k3d cluster with gateway + observability stack
#
# Prerequisites: k3d, docker, kubectl, helm
# Usage: ./scripts/k3d-up.sh [--ci]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
CLUSTER_NAME="${K3D_CLUSTER_NAME:-gateway-dev}"
CI_MODE=false
NAMESPACE="gateway"

if [[ "${1:-}" == "--ci" ]]; then
    CI_MODE=true
fi

log() { echo "==> $*"; }
die() { echo "ERROR: $*" >&2; exit 1; }

cleanup_on_failure() {
    if [[ "$CI_MODE" == "true" ]]; then
        log "CI mode: cleaning up on failure..."
        k3d cluster delete "$CLUSTER_NAME" 2>/dev/null || true
    fi
}
trap cleanup_on_failure ERR

# --- Preflight ---
for cmd in k3d docker kubectl helm; do
    command -v "$cmd" &>/dev/null || die "$cmd is required but not found"
done

# --- Create k3d cluster ---
if k3d cluster list 2>/dev/null | grep -q "$CLUSTER_NAME"; then
    log "Cluster '$CLUSTER_NAME' already exists, reusing"
else
    log "Creating k3d cluster: $CLUSTER_NAME"
    k3d cluster create "$CLUSTER_NAME" \
        --servers 1 \
        --agents 1 \
        --wait \
        --timeout 120s
fi

kubectl cluster-info --context "k3d-$CLUSTER_NAME" >/dev/null 2>&1 \
    || die "Cannot reach k3d cluster"

# --- Create namespace ---
kubectl create namespace "$NAMESPACE" --dry-run=client -o yaml | kubectl apply -f -

# --- Build and load images ---
log "Building gateway image..."
docker build -t gateway-local:k3d -f "$REPO_ROOT/Dockerfile" "$REPO_ROOT"

log "Building mock-provider image..."
docker build -t mock-provider-local:k3d -f "$REPO_ROOT/crates/mock-provider/Dockerfile" "$REPO_ROOT"

log "Loading images into k3d cluster..."
k3d image import gateway-local:k3d -c "$CLUSTER_NAME"
k3d image import mock-provider-local:k3d -c "$CLUSTER_NAME"

# --- Deploy observability stack ---
log "Deploying observability stack..."
kubectl apply -f "$REPO_ROOT/config/observability/k3d/otel-collector.yaml" -n "$NAMESPACE"
kubectl apply -f "$REPO_ROOT/config/observability/k3d/prometheus.yaml" -n "$NAMESPACE"
kubectl apply -f "$REPO_ROOT/config/observability/k3d/grafana-configmaps.yaml" -n "$NAMESPACE"
kubectl apply -f "$REPO_ROOT/config/observability/k3d/grafana.yaml" -n "$NAMESPACE"
kubectl apply -f "$REPO_ROOT/config/observability/k3d/loki.yaml" -n "$NAMESPACE"
kubectl apply -f "$REPO_ROOT/config/observability/k3d/tempo.yaml" -n "$NAMESPACE"

# --- Deploy mock-provider ---
log "Deploying mock-provider..."
kubectl apply -f "$REPO_ROOT/config/observability/k3d/mock-provider.yaml" -n "$NAMESPACE"

# --- Deploy gateway via Helm ---
log "Installing gateway via Helm..."
helm upgrade --install gateway "$REPO_ROOT/helm" \
    -n "$NAMESPACE" \
    -f "$REPO_ROOT/config/observability/k3d-values.yaml" \
    --wait \
    --timeout 120s

# --- Wait for readiness ---
log "Waiting for gateway to be ready..."
kubectl wait --for=condition=ready pod \
    -l app.kubernetes.io/name=gateway \
    -n "$NAMESPACE" \
    --timeout=120s

log "Waiting for observability stack..."
kubectl wait --for=condition=ready pod \
    -l app=otel-collector \
    -n "$NAMESPACE" \
    --timeout=60s 2>/dev/null || true

# --- Verify ---
log "Verifying services..."
kubectl get pods -n "$NAMESPACE"

# --- Port-forward instructions ---
cat <<EOF

==> k3d cluster '$CLUSTER_NAME' is ready!

Services deployed:
  - Gateway:      http://localhost:8080 (port-forward)
  - Mock Provider: http://localhost:8081 (port-forward)
  - Grafana:      http://localhost:3000 (port-forward, admin/admin)
  - Prometheus:   http://localhost:9090 (port-forward)
  - OTel Collector: OTLP gRPC :4317, HTTP :4318

Port-forward examples:
  kubectl port-forward -n $NAMESPACE svc/gateway 8080:8080 &
  kubectl port-forward -n $NAMESPACE svc/grafana 3000:3000 &
  kubectl port-forward -n $NAMESPACE svc/prometheus 9090:9090 &

Teardown:
  $SCRIPT_DIR/k3d-down.sh
EOF
