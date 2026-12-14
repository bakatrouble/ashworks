#!/bin/bash
# usage: scripts/gate.sh <worktree> <target-dir> <logdir>
#
# Full merge-candidate gate: fmt + layout (fail-fast), workspace clippy
# (--keep-going so one pass surfaces every crate's errors), workspace
# nextest, doctests, release build, fabricated parity run.
# Writes per-stage logs and rc.txt ("stage=exit" lines + DONE) in logdir.
set -u
cd "$1" || exit 1
export CARGO_TARGET_DIR="$2"
mkdir -p "$3"
L="$3"
: > "$L/rc.txt"
stage() {
    local name="$1"; shift
    local start=$SECONDS
    "$@" > "$L/$name.log" 2>&1
    local rc=$?
    echo "$name=$rc elapsed=$((SECONDS-start))s" >> "$L/rc.txt"
    return $rc
}
# Reflink-copied targets keep test binaries built at the old checkout path
# (env!("CARGO_MANIFEST_DIR") is baked in); touch test sources to rebuild them.
find crates -path '*/tests/*' -name '*.rs' -exec touch {} +
stage fmt cargo fmt --all -- --check
stage layout python3 -I scripts/check-layout.py
stage clippy cargo clippy --workspace --all-targets --keep-going -- -D warnings
stage nextest cargo nextest run --workspace --no-fail-fast -E 'not test(=fabricated_parity)'
stage doc cargo test --workspace --doc
stage build cargo build --release -p mxmlc-cli -p compc-cli
stage run env MXMLC_CLI="$2/release/mxmlc-cli" tests/fabricated/run.sh --report "$L/report.jsonl"
echo DONE >> "$L/rc.txt"
