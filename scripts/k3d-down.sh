#!/usr/bin/env bash
set -euo pipefail

# k3d-down.sh — delete the local k3d cluster
#
# Usage: ./scripts/k3d-down.sh

CLUSTER_NAME="${K3D_CLUSTER_NAME:-gateway-dev}"

log() { echo "==> $*"; }

if k3d cluster list 2>/dev/null | grep -q "$CLUSTER_NAME"; then
    log "Deleting k3d cluster: $CLUSTER_NAME"
    k3d cluster delete "$CLUSTER_NAME"
    log "Cluster deleted"
else
    log "Cluster '$CLUSTER_NAME' does not exist, nothing to do"
fi
