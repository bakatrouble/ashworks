#!/usr/bin/env bash
# Full workspace gates: layout, fmt, clippy, tests (nextest), fabricated parity.
# Usage: scripts/gates.sh [--skip-fabricated]
#
# Every run gets a run id and preserves its complete log at
# /tmp/opencode/gates-<run-id>/gates.log. The fabricated report lands next
# to it (override with FABRICATED_REPORT); the newest report is also linked
# as /tmp/opencode/fabricated-report.jsonl for convenience. When the
# fabricated stage ran (no --skip-fabricated, no FABRICATED_FILTER) and a
# baseline report exists at $FABRICATED_BASELINE (default
# /tmp/opencode/fabricated-baseline.jsonl), a final `parity` stage fails
# the run if any baseline-matching case was lost or went missing
# (scripts/check-parity.py). Seed/refresh the baseline by copying a
# verified master report there.
#
# The fabricated suite is excluded from the nextest run (it needs the
# release binary) and executed once, properly, via tests/fabricated/run.sh.
set -u
cd "$(dirname "$0")/.."

RUN_ID="${RUN_ID:-$(date +%Y%m%d%H%M%S)-$$}"
RUN_DIR="${RUN_DIR:-/tmp/opencode/gates-$RUN_ID}"
export RUN_ID RUN_DIR

if [ -z "${GATES_REEXEC:-}" ]; then
  mkdir -p "$RUN_DIR"
  export GATES_REEXEC=1
  set -o pipefail
  bash "$0" "$@" 2>&1 | tee "$RUN_DIR/gates.log"
  exit $?
fi

export FABRICATED_REPORT="${FABRICATED_REPORT:-$RUN_DIR/fabricated-report.jsonl}"

fail=0
stage() {
  name="$1"; shift
  echo "== $name"
  t0=$SECONDS
  if "$@" ; then
    echo "== $name ok ($((SECONDS - t0))s)"
  else
    echo "== $name FAILED ($((SECONDS - t0))s)"
    fail=1
  fi
}

echo "== gates run $RUN_ID (log $RUN_DIR/gates.log, report $FABRICATED_REPORT)"

stage layout python3 -I scripts/check-layout.py
stage fmt cargo fmt --all -- --check
stage clippy cargo clippy --workspace --all-targets -- -D warnings
stage tests cargo nextest run --workspace -E 'not test(fabricated_parity)'

if [ "${1:-}" != "--skip-fabricated" ]; then
  stage fabricated tests/fabricated/run.sh --report "$FABRICATED_REPORT"
  if [ -f "$FABRICATED_REPORT" ] && [ "$FABRICATED_REPORT" != "/tmp/opencode/fabricated-report.jsonl" ]; then
    ln -sf "$FABRICATED_REPORT" /tmp/opencode/fabricated-report.jsonl
  fi
  if [ -z "${FABRICATED_FILTER:-}" ]; then
    BASELINE="${FABRICATED_BASELINE:-/tmp/opencode/fabricated-baseline.jsonl}"
    if [ -f "$BASELINE" ]; then
      stage parity python3 -I scripts/check-parity.py "$BASELINE" "$FABRICATED_REPORT"
    else
      echo "== parity baseline $BASELINE not found; zero-loss check skipped"
    fi
  fi
fi

echo "== gates done (fail=$fail)"
exit "$fail"
