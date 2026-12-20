#!/usr/bin/env bash
# Regenerate expected fingerprints for the fabricated mxml corpus.
#
# Replays every kept case in tests/fabricated/mxml/cases through the
# reference mxmlc (binary SDK, never ant-built) and rewrites expect.json.
# Usage: tests/fabricated/mxml/rebless.sh [--case <id>]...
set -u
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
CASES="$ROOT/tests/fabricated/mxml/cases"
GEN="$ROOT/tests/fabricated/mxml/gen"

only=()
while [ $# -gt 0 ]; do
  case "$1" in
    --case) only+=("$2"); shift 2;;
    *) echo "unknown flag: $1" >&2; exit 2;;
  esac
done

[ -d "$CASES" ] || { echo "no cases dir: $CASES" >&2; exit 2; }
n=0
if [ "${#only[@]}" -eq 0 ]; then
  for d in "$CASES"/*/; do only+=("$(basename "$d")"); done
fi
for cid in "${only[@]}"; do
  [ -d "$CASES/$cid" ] || { echo "MISS $cid" >&2; continue; }
  work="$(mktemp -d "${TMPDIR:-/tmp}/rebless-XXXXXX")"
  if python3 "$GEN/fingerprint.py" --case "$CASES/$cid" --work "$work" --write \
      >/dev/null 2>&1; then
    n=$((n + 1))
  else
    echo "FAIL $cid" >&2
  fi
  rm -rf "$work"
done
echo "reblessed $n cases"
