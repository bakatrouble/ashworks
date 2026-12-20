#!/usr/bin/env bash
# Fabricated-corpus parity runner: builds the port in release mode and runs
# the golden-harness `fabricated` test target over every case in every area
# index, in parallel with a per-case timeout.
#
# Usage:
#   tests/fabricated/run.sh [--jobs N] [--timeout SECS] [--strict]
#     [--filter areas-or-ids] [--report PATH] [--old-goldens]
#
# Env overrides: FABRICATED_JOBS, FABRICATED_TIMEOUT_SECS, FABRICATED_STRICT,
# FABRICATED_FILTER, FABRICATED_REPORT, FABRICATED_OLD_GOLDENS, ASH_CLASSIC,
# FLEX_HOME.
# The Chumsky parser is the default; set ASC_PARSER=handwritten to run the
# corpus against the handwritten oracle instead (forwarded to case children).
# Report: fabricated-report-<UTC stamp>-<pid>.jsonl under the temp dir by default
# (a new file per run, never overwritten); --report or FABRICATED_REPORT
# overrides it.
set -u
cd "$(dirname "$0")/../.."

# Default jobs: caller-set FABRICATED_JOBS wins, then --jobs, else
# clamp(nproc-4, 8, 24) — sized for a solo run, mirroring scripts/gate.sh.
JOBS="${FABRICATED_JOBS:-}"
if [ -z "$JOBS" ]; then
  JOBS="$(nproc 2>/dev/null || echo 8)"
  JOBS=$((JOBS - 4))
  [ "$JOBS" -lt 8 ] && JOBS=8
  [ "$JOBS" -gt 24 ] && JOBS=24
fi
TIMEOUT="120"
STRICT=""
FILTER=""
OLD_GOLDENS=""
REPORT="${TMPDIR:-/tmp}/fabricated-report-$(date -u +%Y%m%dT%H%M%SZ)-$$.jsonl"

while [ $# -gt 0 ]; do
  case "$1" in
    --jobs) JOBS="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --strict) STRICT="1"; shift ;;
    --filter) FILTER="$2"; shift 2 ;;
    --report) REPORT="$2"; shift 2 ;;
    --old-goldens) OLD_GOLDENS="1"; shift ;;
    --all-cases) shift ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

export FLEX_HOME="${FLEX_HOME:-"$HOME/Applications/apache-flex-sdk-4.16.1-bin"}"
# Warm cross-process SWC catalog cache (FLEX-314): one fresh cache dir
# per run, shared by every case subprocess through env inheritance
# (children inherit the harness env; the compiler keys entries by SWC
# content hash). A caller-set FLEX_CATALOG_CACHE_DIR wins; the disk
# layer is otherwise default-on (FLEX_CATALOG_CACHE=off disables it).
export FLEX_CATALOG_CACHE_DIR="${FLEX_CATALOG_CACHE_DIR:-${TMPDIR:-/tmp}/fabricated-catalog-cache-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export FABRICATED_JOBS="$JOBS"
export FABRICATED_TIMEOUT_SECS="$TIMEOUT"
export FABRICATED_REPORT="$REPORT"
[ -n "$STRICT" ] && export FABRICATED_STRICT="1"
[ -n "$FILTER" ] && export FABRICATED_FILTER="$FILTER"
# Default: the full fabricated corpus (including coverage-added synthetic
# inputs). --old-goldens restricts to the pre-coverage 497-case list.
if [ -n "$OLD_GOLDENS" ] || [ "${FABRICATED_OLD_GOLDENS:-}" = "1" ]; then
  export FABRICATED_OLD_GOLDENS=1
else
  unset FABRICATED_OLD_GOLDENS
fi

echo "building flex-sdk-cli (ashworks-compat multicall binary, release)..." >&2
cargo build --release -p flex-sdk-cli || exit 1

echo "running fabricated parity (jobs=$JOBS timeout=${TIMEOUT}s)..." >&2
cargo test --release -p golden-harness --test fabricated -- --nocapture --test-threads=1
