#!/bin/bash
# usage: scripts/gate.sh [--skip-fabricated|--confirm-only <lane-gate-dir>] <worktree> <target-dir> <logdir>
#
# Full merge-candidate gate: fmt + layout (fail-fast), workspace clippy
# (--keep-going so one pass surfaces every crate's errors), workspace
# nextest, doctests, release build, fabricated parity run.
# Writes per-stage logs, rc.txt ("stage=exit elapsed=Ns" lines, a
# head=<sha> line for the exact tree gated, DONE) in logdir.
#
# --skip-fabricated: skip release build + fabricated run (use when the lane
# already ran fabricated on this exact tree after self-rebasing; the lead
# then only confirms fmt/clippy/tests and compares the lane's report).
#
# --confirm-only <lane-gate-dir>: the lane ran the FULL gate on its final
# rebased tree into <lane-gate-dir>. The lead re-verifies cheaply against
# that exact tree: fmt + layout rerun here (~seconds), lane rc.txt must
# show every stage 0 with head=<this worktree's HEAD>, and check-parity
# must pass on the lane's own report.jsonl vs $PARITY_BASELINE
# (default ~/tmp/gates/v08t/report.jsonl). Merge trains (stack tree !=
# any lane tree) still take the full gate, once, on the stack.
#
# FABRICATED_JOBS caps the fabricated run's parallel compile workers
# (default nproc). With several lanes running at once, cap each lane
# (e.g. FABRICATED_JOBS=8 for 4 lanes on 32 threads) — uncapped lanes
# oversubscribe the box ~4x and every gate gets slower, not faster.
set -u
MODE="full"
LANE_GATE=""
case "${1:-}" in
    --skip-fabricated) MODE="skip-fab"; shift ;;
    --confirm-only) MODE="confirm"; LANE_GATE="$2"; shift 2 ;;
esac
cd "$1" || exit 1
WT="$PWD"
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
finish() {
    echo "head=$(git rev-parse HEAD)" >> "$L/rc.txt"
    echo DONE >> "$L/rc.txt"
}
# Reflink-copied targets keep test binaries built at the old checkout path
# (env!("CARGO_MANIFEST_DIR") is baked in); touch test sources to rebuild
# them — once per (target, worktree) pair, not on every gate run.
MARKER="$2/.gate-touch-marker"
if [ "$(cat "$MARKER" 2>/dev/null)" != "$WT" ]; then
    find crates -path '*/tests/*' -name '*.rs' -exec touch {} +
    printf '%s' "$WT" > "$MARKER"
fi
stage fmt cargo fmt --all -- --check || { finish; exit 1; }
stage layout python3 -I scripts/check-layout.py || { finish; exit 1; }

if [ "$MODE" = "confirm" ]; then
    FAIL=0
    LANE_RC="$LANE_GATE/rc.txt"
    HEAD_WT="$(git rev-parse HEAD)"
    HEAD_LANE="$(sed -n 's/^head=//p' "$LANE_RC" 2>/dev/null)"
    if [ -z "$HEAD_LANE" ]; then
        echo "confirm: lane rc.txt has no head= line (pre-head gate format): $LANE_RC" >> "$L/rc.txt"; FAIL=1
    elif [ "$HEAD_LANE" != "$HEAD_WT" ]; then
        echo "confirm: lane gated $HEAD_LANE, worktree HEAD is $HEAD_WT" >> "$L/rc.txt"; FAIL=1
    fi
    for s in fmt layout clippy nextest doc build run; do
        if ! grep -q "^$s=0 " "$LANE_RC" 2>/dev/null && ! grep -q "^$s=0$" "$LANE_RC" 2>/dev/null; then
            echo "confirm: lane stage $s not clean in $LANE_RC" >> "$L/rc.txt"; FAIL=1
        fi
    done
    # fmt/layout were just rerun above (recorded at the top of rc.txt);
    # the remaining stages are covered by the lane's rc on this HEAD.
    for s in clippy nextest doc build run; do
        echo "$s=skipped-lane elapsed=0s" >> "$L/rc.txt"
    done
    if [ ! -f "$LANE_GATE/report.jsonl" ]; then
        echo "confirm: no lane report at $LANE_GATE/report.jsonl" >> "$L/rc.txt"; FAIL=1
    else
        BASE="${PARITY_BASELINE:-$HOME/tmp/gates/v08t/report.jsonl}"
        if python3 scripts/check-parity.py "$BASE" "$LANE_GATE/report.jsonl" > "$L/parity.log" 2>&1; then
            echo "parity=0 elapsed=0s" >> "$L/rc.txt"
        else
            echo "parity=1 elapsed=0s" >> "$L/rc.txt"; FAIL=1
        fi
    fi
    echo "confirm=$FAIL elapsed=0s" >> "$L/rc.txt"
    finish
    exit $FAIL
fi

stage clippy cargo clippy --workspace --all-targets --keep-going -- -D warnings
stage nextest cargo nextest run --workspace --no-fail-fast -E 'not test(=fabricated_parity)'
stage doc cargo test --workspace --doc
if [ "$MODE" != "skip-fab" ]; then
    stage build cargo build --release -p mxmlc-cli -p compc-cli
    stage run env MXMLC_CLI="$2/release/mxmlc-cli" tests/fabricated/run.sh --jobs "${FABRICATED_JOBS:-$(nproc 2>/dev/null || echo 8)}" --report "$L/report.jsonl"
else
    echo "build=skipped elapsed=0s" >> "$L/rc.txt"
    echo "run=skipped elapsed=0s" >> "$L/rc.txt"
fi
finish
