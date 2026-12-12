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
# Dual-run: ASC_PARSER=chumsky builds mxmlc-cli with the spike parser
# compiled in and runs the corpus through it (production is default).
# Report: /tmp/opencode/fabricated-report.jsonl (JSON lines per case).
set -u
cd "$(dirname "$0")/../.."

JOBS="$(nproc 2>/dev/null || echo 8)"
TIMEOUT="120"
STRICT=""
FILTER=""
REPORT="/tmp/opencode/fabricated-report.jsonl"

while [ $# -gt 0 ]; do
  case "$1" in
    --jobs) JOBS="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --strict) STRICT="1"; shift ;;
    --filter) FILTER="$2"; shift 2 ;;
    --report) REPORT="$2"; shift 2 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

export FLEX_HOME="${FLEX_HOME:-/home/user/Applications/apache-flex-sdk-4.16.1-bin}"
export FABRICATED_JOBS="$JOBS"
export FABRICATED_TIMEOUT_SECS="$TIMEOUT"
export FABRICATED_REPORT="$REPORT"
[ -n "$STRICT" ] && export FABRICATED_STRICT="1"
[ -n "$FILTER" ] && export FABRICATED_FILTER="$FILTER"

echo "building mxmlc-cli (release)..." >&2
if [ "${ASC_PARSER:-}" = "chumsky" ]; then
  export ASC_PARSER
  cargo build --release -p mxmlc-cli --features chumsky-parser || exit 1
else
  cargo build --release -p mxmlc-cli || exit 1
fi

echo "running fabricated parity (jobs=$JOBS timeout=${TIMEOUT}s)..." >&2
cargo test --release -p golden-harness --test fabricated -- --nocapture --test-threads=1
