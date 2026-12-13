#!/usr/bin/env bash
# Merge a reviewed stack only after the full gate passes on the candidate.
#
# Usage: bash scripts/merge-stack.sh <commit>
#
# Builds the candidate merge (current master + <commit>) in a scratch
# worktree at /tmp/opencode/candidate-<pid>, runs the full gates there
# (layout, fmt, clippy, nextest, fabricated parity + zero-loss baseline
# check) with CARGO_TARGET_DIR shared from the main checkout, and only on
# success fast-forwards master to the candidate merge. On failure master
# is untouched and the candidate worktree is kept for inspection (remove
# it with: git worktree remove --force /tmp/opencode/candidate-<pid>).
# Run one candidate at a time: the shared target dir serializes builds.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
COMMIT="${1:?usage: merge-stack.sh <commit>}"
git -C "$ROOT" rev-parse --verify "$COMMIT^{commit}" >/dev/null 2>&1 \
  || { echo "merge-stack: unknown commit $COMMIT" >&2; exit 2; }

BASE="$(git -C "$ROOT" rev-parse master)"
WT="/tmp/opencode/candidate-$$"
export RUN_ID="candidate-$$"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export FABRICATED_BASELINE="${FABRICATED_BASELINE:-/tmp/opencode/fabricated-baseline.jsonl}"

if [ -e "$WT" ]; then
  echo "merge-stack: $WT already exists" >&2
  exit 2
fi
git -C "$ROOT" worktree add --detach "$WT" "$BASE" >/dev/null \
  || { echo "merge-stack: worktree add failed" >&2; exit 1; }
echo "merge-stack: candidate $WT (base ${BASE:0:12} + $COMMIT)"

# Tests include files from untracked trees at the checkout root (e.g. the
# SDK source dir flex-css fixtures read); replicate them as links.
for entry in "$ROOT"/*; do
  name="$(basename "$entry")"
  [ "$name" = "target" ] && continue
  git -C "$ROOT" ls-files --error-unmatch -- "$name" >/dev/null 2>&1 && continue
  if [ ! -e "$WT/$name" ]; then
    ln -s "$entry" "$WT/$name"
    echo "merge-stack: linked untracked asset $name"
  fi
done

cd "$WT" || exit 1
if ! git merge --no-edit "$COMMIT"; then
  echo "merge-stack: merge conflicts; master untouched, candidate kept at $WT" >&2
  exit 1
fi
MERGE="$(git rev-parse HEAD)"

bash scripts/gates.sh
status=$?
if [ "$status" -ne 0 ]; then
  echo "merge-stack: gates FAILED (log /tmp/opencode/gates-$RUN_ID/gates.log);" >&2
  echo "merge-stack: master untouched, candidate merge $MERGE kept at $WT" >&2
  exit 1
fi

if ! git -C "$ROOT" merge --ff-only "$MERGE"; then
  echo "merge-stack: gates passed on $MERGE but master moved or the main" >&2
  echo "merge-stack: checkout is dirty; fast-forward manually from $WT" >&2
  exit 1
fi
git -C "$ROOT" worktree remove "$WT" \
  || echo "merge-stack: remove $WT manually (already merged)"
echo "merge-stack: master advanced to $(git -C "$ROOT" rev-parse --short master)" \
  "(report /tmp/opencode/gates-$RUN_ID/fabricated-report.jsonl)"
