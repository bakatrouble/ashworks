#!/usr/bin/env bash
# Full workspace gates: layout, fmt, clippy, tests (nextest), fabricated parity.
# Usage: scripts/gates.sh [--skip-fabricated]
# The fabricated suite is excluded from the nextest run (it needs the
# release binary) and executed once, properly, via tests/fabricated/run.sh.
set -u
cd "$(dirname "$0")/.."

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

stage layout python3 -I scripts/check-layout.py
stage fmt cargo fmt --all -- --check
stage clippy cargo clippy --workspace --all-targets -- -D warnings
stage tests cargo nextest run --workspace -E 'not test(fabricated_parity)'

if [ "${1:-}" != "--skip-fabricated" ]; then
  stage fabricated tests/fabricated/run.sh
fi

echo "== gates done (fail=$fail)"
exit "$fail"
