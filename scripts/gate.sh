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
# Relevance skip (automatic, user direction 2026-12-17): when the
# committed diff vs merge-base(master) touches no compiler-output-
# relevant path (see SKIP_FAB derivation below), build+run are
# recorded as skipped-no-compiler-touch instead of running the
# synthetic suite. Dirty trees and empty diffs always run full.
#
# --confirm-only <lane-gate-dir>: the lane ran the FULL gate on its final
# rebased tree into <lane-gate-dir>. The lead re-verifies cheaply against
# that exact tree: fmt + layout rerun here (~seconds), lane rc.txt must
# show every stage 0 with head=<this worktree's HEAD>, and check-parity
# must pass on the lane's own report.jsonl vs $PARITY_BASELINE
# (default ~/tmp/gates/v08t/report.jsonl). Merge trains (stack tree !=
# any lane tree) still take the full gate, once, on the stack.
#
# Reference-skip enforcement (FLEX-268): the gate does NOT export
# FLEX_HOME (ambient FLEX_HOME contaminates port behavior in
# several tests). Tests locate the reference SDK via the shared
# helper ($FLEX_HOME if the user set it, else
# $HOME/Applications/apache-flex-sdk-4.16.1-bin) and log the
# canonical `SKIP reference SDK absent` marker to
# $GOLDEN_SKIP_LOG (exported below, per-gate file in the logdir).
# After nextest, the gate fails (refskip=1) when the SDK exists
# at the standard path but any test logged a reference-absent
# skip. Standard path is resolved via $HOME, never via FLEX_HOME.
#
# FABRICATED_JOBS caps the fabricated run's parallel compile workers.
# Default (a caller-set FABRICATED_JOBS still wins) is adaptive:
# clamp(nproc-4, 8, 24) — a solo gate on this 32-thread box therefore
# runs 24 workers. With several lanes running at once, still cap each
# lane explicitly (e.g. FABRICATED_JOBS=8 for 4 lanes on 32 threads) —
# uncapped lanes oversubscribe the box ~4x and every gate gets slower,
# not faster.
#
# Tiered fabricated runs: scripts/filter-areas.sh derives an area
# filter from the diff vs master (leaf crates -> their areas; any core
# crate -> FULL). The effective filter is recorded as filter=<areas>
# or filter=full in rc.txt. --confirm-only recomputes the derivation
# on the worktree HEAD and rejects a lane that ran filtered when the
# diff touches core; subset reports are parity-checked with
# check-parity.py --subset. FABRICATED_FILTER set explicitly in the
# environment overrides derivation for the run stage (dev loops);
# confirm-only then only accepts it when it matches the derivation.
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
mkdir -p "$2" "$3"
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
# Tiered-filter derivation (see header). Explicit FABRICATED_FILTER wins.
DERIVED="$(scripts/filter-areas.sh "$WT" 2>/dev/null || echo FULL)"
if [ -n "${FABRICATED_FILTER:-}" ]; then
    EFFECTIVE_FILTER="$FABRICATED_FILTER"
elif [ "$DERIVED" != "FULL" ]; then
    EFFECTIVE_FILTER="$DERIVED"
else
    EFFECTIVE_FILTER=""
fi
# Synthetic-suite relevance (user direction 2026-12-17): skip the
# build+run stages when the committed diff vs merge-base(master)
# touches no compiler-output-relevant path. ffdec-lib (decompiler,
# never linked into compiler crates), docs, and auxiliary CLIs
# cannot change fabricated-parity output. Conservative guards:
# dirty trees and empty diffs (gating master itself) always run.
SKIP_FAB=""
if [ "$MODE" != "confirm" ] && [ "$MODE" != "skip-fab" ]; then
    BASE_FAB="$(git merge-base HEAD master 2>/dev/null || echo "")"
    if [ -n "$BASE_FAB" ] && [ "$BASE_FAB" != "$(git rev-parse HEAD)" ] \
        && [ -z "$(git status --porcelain -- crates tests scripts Cargo.toml Cargo.lock | head -1)" ]; then
        FAB_CHANGED="$(git diff --name-only "$BASE_FAB"..HEAD)"
        case "$FAB_CHANGED" in
            *crates/abc/*|*crates/abc-*/*|*crates/asc-frontend/*|*crates/asc-parser/*|\
            *crates/asc-semantics/*|*crates/flex-ids/*|*crates/flex-xfl-compile/*|*crates/flex-as3/*|\
            *crates/flex-compiler/*|*crates/flex-compiler-core/*|*crates/flex-driver/*|*crates/flex-resolve/*|*crates/flex-prelink/*|*crates/flex-mxml/*|\
            *crates/flex-swc/*|*crates/flex-linker/*|*crates/flex-config/*|\
            *crates/flex-config-derive/*|*crates/flex-css/*|*crates/flex-media/*|\
            *crates/flex-xfl/*|*crates/flex-localization/*|\
            *crates/genco-as2/*|*crates/genco-as3/*|*crates/genco-xml/*|\
            *bin/flex-sdk-cli/*|\
            *test/golden-harness/*|*tests/fabricated/*|*Cargo.toml*|*Cargo.lock*|\
            *scripts/gate.sh*|*scripts/filter-areas.sh*|*scripts/check-parity.py*)
                ;;
            *)
                SKIP_FAB=1
                ;;
        esac
    fi
fi
# Adaptive fabricated-jobs default (see header): clamp(nproc-4, 8, 24).
# A caller-set FABRICATED_JOBS wins over the computed default.
NPROC="$(nproc 2>/dev/null || echo 8)"
DEFAULT_FAB_JOBS=$((NPROC - 4))
[ "$DEFAULT_FAB_JOBS" -lt 8 ] && DEFAULT_FAB_JOBS=8
[ "$DEFAULT_FAB_JOBS" -gt 24 ] && DEFAULT_FAB_JOBS=24
FAB_JOBS="${FABRICATED_JOBS:-$DEFAULT_FAB_JOBS}"
finish() {
    echo "head=$(git rev-parse HEAD)" >> "$L/rc.txt"
    if [ -n "$SKIP_FAB" ]; then
        echo "filter=skipped-no-compiler-touch" >> "$L/rc.txt"
    else
        echo "filter=${EFFECTIVE_FILTER:-full}" >> "$L/rc.txt"
    fi
    echo DONE >> "$L/rc.txt"
}
# No touch step for reflink-copied targets: test code looks paths up
# at run time (FLEX-262), so copied binaries stay valid in a new
# worktree path and are reused without recompiling.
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
        if ! grep -Eq "^$s=(0|skipped-no-compiler-touch)( |$)" "$LANE_RC" 2>/dev/null; then
            echo "confirm: lane stage $s not clean in $LANE_RC" >> "$L/rc.txt"; FAIL=1
        fi
    done
    # fmt/layout were just rerun above (recorded at the top of rc.txt);
    # the remaining stages are covered by the lane's rc on this HEAD.
    for s in clippy nextest doc build run; do
        echo "$s=skipped-lane elapsed=0s" >> "$L/rc.txt"
    done
    # Tier check: recompute the derivation on this HEAD. A lane that ran
    # FULL is always acceptable; a filtered lane is acceptable only when
    # the derivation itself is that filter (leaf-only diff). Old lane
    # gates without a filter= line predate tiering and ran FULL.
    LANE_FILTER="$(sed -n 's/^filter=//p' "$LANE_RC" 2>/dev/null | tail -1)"
    SUBSET=""
    if [ -z "$LANE_FILTER" ] || [ "$LANE_FILTER" = "full" ]; then
        :
    elif [ "$DERIVED" = "FULL" ]; then
        echo "confirm: lane ran filtered ($LANE_FILTER) but diff derivation is FULL (core crates touched)" >> "$L/rc.txt"; FAIL=1
    elif [ "$LANE_FILTER" != "$DERIVED" ]; then
        echo "confirm: lane filter $LANE_FILTER != derived $DERIVED for this diff" >> "$L/rc.txt"; FAIL=1
    else
        SUBSET="--subset"
    fi
    if [ ! -f "$LANE_GATE/report.jsonl" ]; then
        echo "confirm: no lane report at $LANE_GATE/report.jsonl" >> "$L/rc.txt"; FAIL=1
    else
        BASE="${PARITY_BASELINE:-$HOME/tmp/gates/v08t/report.jsonl}"
        if python3 scripts/check-parity.py $SUBSET "$BASE" "$LANE_GATE/report.jsonl" > "$L/parity.log" 2>&1; then
            echo "parity=0 elapsed=0s" >> "$L/rc.txt"
        else
            echo "parity=1 elapsed=0s" >> "$L/rc.txt"; FAIL=1
        fi
    fi
    # Reference-skip enforcement carries over from the lane gate
    # (FLEX-268): a lane skip log with the SDK present at the
    # standard path ($HOME-resolved) fails confirmation too.
    if [ -n "${HOME:-}" ] && [ -d "$HOME/Applications/apache-flex-sdk-4.16.1-bin" ] && [ -s "$LANE_GATE/reference-skips.log" ]; then
        echo "confirm: lane logged reference-absent skips (see $LANE_GATE/reference-skips.log)" >> "$L/rc.txt"; FAIL=1
        echo "refskip=1 elapsed=0s" >> "$L/rc.txt"
    else
        echo "refskip=0 elapsed=0s" >> "$L/rc.txt"
    fi
    echo "confirm=$FAIL elapsed=0s" >> "$L/rc.txt"
    finish
    exit $FAIL
fi

stage clippy cargo clippy --workspace --all-targets --keep-going -- -D warnings
# Reference-absent skips append to this file (see header); truncated
# fresh per gate run. Test processes inherit the env through nextest.
export GOLDEN_SKIP_LOG="$L/reference-skips.log"
: > "$GOLDEN_SKIP_LOG"
# Default nextest profile from .config/nextest.toml applies (120s
# slow-timeout cap, per-test overrides for known long tests; FLEX-261 E).
stage nextest cargo nextest run --workspace --no-fail-fast -E 'not test(=fabricated_parity)'
# Fail on silent reference skips when the SDK is installed at the
# standard path (located via $HOME, never FLEX_HOME; FLEX-268).
REFSKIP_FAIL=0
if [ -n "${HOME:-}" ] && [ -d "$HOME/Applications/apache-flex-sdk-4.16.1-bin" ] && [ -s "$GOLDEN_SKIP_LOG" ]; then
    echo "refskip: reference SDK present at $HOME/Applications/apache-flex-sdk-4.16.1-bin but tests logged reference-absent skips:" >> "$L/rc.txt"
    while IFS= read -r _line; do echo "refskip: $_line" >> "$L/rc.txt"; done < "$GOLDEN_SKIP_LOG"
    REFSKIP_FAIL=1
fi
echo "refskip=$REFSKIP_FAIL elapsed=0s" >> "$L/rc.txt"
if [ "$REFSKIP_FAIL" != 0 ]; then
    finish
    exit 1
fi
stage doc cargo test --workspace --doc
if [ "$MODE" != "skip-fab" ] && [ -z "$SKIP_FAB" ]; then
    stage build cargo build --release -p flex-sdk-cli
    if [ -n "$EFFECTIVE_FILTER" ]; then
        stage run env ASH_CLASSIC="$2/release/ashworks-compat" tests/fabricated/run.sh --jobs "$FAB_JOBS" --filter "$EFFECTIVE_FILTER" --report "$L/report.jsonl"
    else
        stage run env ASH_CLASSIC="$2/release/ashworks-compat" tests/fabricated/run.sh --jobs "$FAB_JOBS" --report "$L/report.jsonl"
    fi
elif [ -n "$SKIP_FAB" ]; then
    echo "build=skipped-no-compiler-touch elapsed=0s" >> "$L/rc.txt"
    echo "run=skipped-no-compiler-touch elapsed=0s" >> "$L/rc.txt"
else
    echo "build=skipped elapsed=0s" >> "$L/rc.txt"
    echo "run=skipped elapsed=0s" >> "$L/rc.txt"
fi
finish
