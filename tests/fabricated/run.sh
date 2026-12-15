#!/usr/bin/env bash
# Fabricated-corpus parity runner: builds the port in release mode and runs
# the golden-harness `fabricated` test target over every case in every area
# index, in parallel with a per-case timeout.
#
# Usage:
#   tests/fabricated/run.sh [--jobs N] [--timeout SECS] [--strict]
#     [--filter areas-or-ids] [--report PATH]
#
# Env overrides: FABRICATED_JOBS, FABRICATED_TIMEOUT_SECS, FABRICATED_STRICT,
# FABRICATED_FILTER, FABRICATED_REPORT, MXMLC_CLI, FLEX_HOME.
# Report: /tmp/opencode/fabricated-report-<UTC stamp>-<pid>.jsonl by default
# (a new file per run, never overwritten); --report or FABRICATED_REPORT
# overrides it.
set -u
cd "$(dirname "$0")/../.."

JOBS="$(nproc 2>/dev/null || echo 8)"
TIMEOUT="120"
STRICT=""
FILTER=""
ALL_CASES=""
REPORT="/tmp/opencode/fabricated-report-$(date -u +%Y%m%dT%H%M%SZ)-$$.jsonl"

while [ $# -gt 0 ]; do
  case "$1" in
    --jobs) JOBS="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --strict) STRICT="1"; shift ;;
    --filter) FILTER="$2"; shift 2 ;;
    --report) REPORT="$2"; shift 2 ;;
    --all-cases) ALL_CASES="1"; shift ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

export FLEX_HOME="${FLEX_HOME:-/home/user/Applications/apache-flex-sdk-4.16.1-bin}"
export FABRICATED_JOBS="$JOBS"
export FABRICATED_TIMEOUT_SECS="$TIMEOUT"
export FABRICATED_REPORT="$REPORT"
[ -n "$STRICT" ] && export FABRICATED_STRICT="1"
[ -n "$FILTER" ] && export FABRICATED_FILTER="$FILTER"
# Check runs cover the pre-coverage golden corpus only unless --all-cases
# (or FABRICATED_ALL_CASES=1) asks for the newer coverage golden cases.
if [ -n "$ALL_CASES" ] || [ "${FABRICATED_ALL_CASES:-}" = "1" ]; then
  unset FABRICATED_OLD_GOLDENS
else
  export FABRICATED_OLD_GOLDENS=1
fi

echo "building mxmlc-cli + compc-cli (release)..." >&2
cargo build --release -p mxmlc-cli -p compc-cli || exit 1

echo "running fabricated parity (jobs=$JOBS timeout=${TIMEOUT}s)..." >&2
cargo test --release -p golden-harness --test fabricated -- --nocapture --test-threads=1
