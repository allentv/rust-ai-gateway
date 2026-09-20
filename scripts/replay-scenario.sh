#!/usr/bin/env bash
set -euo pipefail

# replay-scenario.sh — ingest customer OTLP/Log/Trace dumps into the local stack
#
# Usage: ./scripts/replay-scenario.sh <dump-directory> [--dry-run]
#   dump-directory: path containing OTLP JSON traces, Loki log exports, or Tempo JSON
#   --dry-run:      validate files without ingesting
#
# Supported formats:
#   - OTLP JSON traces (*.otlp.json, *-traces.json)
#   - Loki log exports (*-loki.json)
#   - Tempo traces (*-tempo.json)
#
# Prerequisites: curl, jq

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

TEMPO_URL="${TEMPO_URL:-http://localhost:3200}"
LOKI_URL="${LOKI_URL:-http://localhost:3100}"

DRY_RUN=false
DUMP_DIR=""

log() { echo "==> $*"; }
warn() { echo "WARN: $*" >&2; }
die() { echo "ERROR: $*" >&2; exit 1; }

usage() {
    cat <<EOF
Usage: $(basename "$0") <dump-directory> [--dry-run]

Ingest customer trace/log dumps into the local observability stack.

Options:
  --dry-run    Validate files without ingesting
  -h, --help   Show this help

Supported formats:
  OTLP JSON traces   - push to Tempo via OTLP HTTP
  Loki log exports   - push to Loki via push API
  Tempo JSON         - push to Tempo via API
EOF
    exit 0
}

# Parse arguments
while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run) DRY_RUN=true; shift ;;
        -h|--help) usage ;;
        -*) die "Unknown option: $1" ;;
        *)
            if [[ -z "$DUMP_DIR" ]]; then
                DUMP_DIR="$1"; shift
            else
                die "Unexpected argument: $1"
            fi
            ;;
    esac
done

[[ -n "$DUMP_DIR" ]] || die "Usage: $(basename "$0") <dump-directory> [--dry-run]"
[[ -d "$DUMP_DIR" ]] || die "Directory not found: $DUMP_DIR"

for cmd in curl jq; do
    command -v "$cmd" &>/dev/null || die "$cmd is required but not found"
done

# --- Detect and ingest files ---
FILES_FOUND=0
FILES_INGESTED=0
FILES_FAILED=0

detect_format() {
    local file="$1"
    local basename
    basename=$(basename "$file")

    if [[ "$basename" == *"-loki.json" ]]; then
        echo "loki"
    elif [[ "$basename" == *"-tempo.json" ]]; then
        echo "tempo"
    elif [[ "$basename" == *"-traces.json" ]] || [[ "$basename" == *".otlp.json" ]]; then
        echo "otlp"
    else
        # Try to detect from content
        local first_key
        first_key=$(jq -r 'keys[0] // empty' "$file" 2>/dev/null || echo "")
        case "$first_key" in
            resourceSpans) echo "otlp" ;;
            streams) echo "loki" ;;
            traces) echo "tempo" ;;
            *) echo "unknown" ;;
        esac
    fi
}

ingest_otlp() {
    local file="$1"
    log "  Ingesting OTLP traces: $(basename "$file")"
    if [[ "$DRY_RUN" == "true" ]]; then
        local count
        count=$(jq '.resourceSpans | length' "$file" 2>/dev/null || echo "?")
        log "  [dry-run] Would push $count resource spans to Tempo"
        return 0
    fi
    local status
    status=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST \
        -H "Content-Type: application/json" \
        -d @"$file" \
        "$TEMPO_URL/v1/traces" 2>/dev/null || echo "000")
    if [[ "$status" =~ ^2 ]]; then
        log "  ✓ Pushed to Tempo (HTTP $status)"
        return 0
    else
        warn "  ✗ Failed to push to Tempo (HTTP $status)"
        return 1
    fi
}

ingest_loki() {
    local file="$1"
    log "  Ingesting Loki logs: $(basename "$file")"
    if [[ "$DRY_RUN" == "true" ]]; then
        local count
        count=$(jq '.streams | length' "$file" 2>/dev/null || echo "?")
        log "  [dry-run] Would push $count streams to Loki"
        return 0
    fi
    local status
    status=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST \
        -H "Content-Type: application/json" \
        -d @"$file" \
        "$LOKI_URL/loki/api/v1/push" 2>/dev/null || echo "000")
    if [[ "$status" =~ ^2 ]]; then
        log "  ✓ Pushed to Loki (HTTP $status)"
        return 0
    else
        warn "  ✗ Failed to push to Loki (HTTP $status)"
        return 1
    fi
}

ingest_tempo() {
    local file="$1"
    log "  Ingesting Tempo traces: $(basename "$file")"
    if [[ "$DRY_RUN" == "true" ]]; then
        log "  [dry-run] Would push traces to Tempo"
        return 0
    fi
    # Tempo JSON format — push as OTLP
    local status
    status=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST \
        -H "Content-Type: application/json" \
        -d @"$file" \
        "$TEMPO_URL/v1/traces" 2>/dev/null || echo "000")
    if [[ "$status" =~ ^2 ]]; then
        log "  ✓ Pushed to Tempo (HTTP $status)"
        return 0
    else
        warn "  ✗ Failed to push to Tempo (HTTP $status)"
        return 1
    fi
}

log "Scanning $DUMP_DIR for dump files..."

while IFS= read -r -d '' file; do
    FILES_FOUND=$((FILES_FOUND + 1))
    format=$(detect_format "$file")

    case "$format" in
        otlp)
            if ingest_otlp "$file"; then
                FILES_INGESTED=$((FILES_INGESTED + 1))
            else
                FILES_FAILED=$((FILES_FAILED + 1))
            fi
            ;;
        loki)
            if ingest_loki "$file"; then
                FILES_INGESTED=$((FILES_INGESTED + 1))
            else
                FILES_FAILED=$((FILES_FAILED + 1))
            fi
            ;;
        tempo)
            if ingest_tempo "$file"; then
                FILES_INGESTED=$((FILES_INGESTED + 1))
            else
                FILES_FAILED=$((FILES_FAILED + 1))
            fi
            ;;
        unknown)
            warn "Skipping unrecognized format: $file"
            ;;
    esac
done < <(find "$DUMP_DIR" -name '*.json' -type f -print0 | sort -z)

log ""
log "Summary: $FILES_FOUND files found, $FILES_INGESTED ingested, $FILES_FAILED failed"

if [[ "$DRY_RUN" == "true" ]]; then
    log "(dry-run mode — no files were actually ingested)"
fi

if [[ $FILES_FOUND -eq 0 ]]; then
    warn "No JSON files found in $DUMP_DIR"
fi
