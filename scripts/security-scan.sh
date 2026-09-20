#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_DIR"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

FIX=false
REPORT=false
for arg in "$@"; do
    case $arg in
        --fix) FIX=true ;;
        --report) REPORT=true ;;
        *) echo "Unknown argument: $arg"; exit 1 ;;
    esac
done

ensure_mise_tools() {
    if ! command -v mise &> /dev/null; then
        echo -e "${RED}Error: mise not found.${NC}"
        exit 1
    fi
    if ! mise which cargo-audit &> /dev/null; then
        mise install aqua:rustsec/rustsec/cargo-audit
    fi
    if ! mise which cargo-deny &> /dev/null; then
        mise install aqua:EmbarkStudios/cargo-deny
    fi
}

run_audit() {
    echo -e "${BLUE}=== Dependency Vulnerability Audit ===${NC}"
    $(mise which cargo-audit) audit 2>&1 || true
}

run_deny() {
    echo -e "${BLUE}=== License and Dependency Compliance ===${NC}"
    if ! $(mise which cargo-deny) check 2>&1; then
        echo -e "${YELLOW}Deny check failed (see above)${NC}"
    fi
}

run_clippy() {
    echo -e "${BLUE}=== Code Quality and Security Lints ===${NC}"
    cargo clippy --workspace -- -D warnings 2>&1 || true
}

fix_issues() {
    echo -e "${BLUE}=== Attempting Automatic Fixes ===${NC}"
    cargo clippy --workspace --fix --allow-dirty --allow-staged 2>&1 || true
    echo -e "${GREEN}Automatic fixes attempted${NC}"
}

generate_report() {
    local report_file="security-report-$(date +%Y%m%d-%H%M%S).txt"
    echo -e "${BLUE}Generating security report: $report_file${NC}"
    {
        echo "# Security Report - $(date)"
        echo ""
        echo "## Dependency Audit"
        $(mise which cargo-audit) audit 2>&1 || true
        echo ""
        echo "## License Compliance"
        $(mise which cargo-deny) check 2>&1 || true
        echo ""
        echo "## Code Quality"
        cargo clippy --workspace -- -D warnings 2>&1 || true
    } > "$report_file"
    echo -e "${GREEN}Report saved to: $report_file${NC}"
}

main() {
    ensure_mise_tools
    run_audit
    run_deny
    run_clippy
    if $FIX; then
        echo ""
        fix_issues
    fi
    if $REPORT; then
        echo ""
        generate_report
    fi
    echo -e "${GREEN}=== Security scan complete ===${NC}"
}

main "$@"