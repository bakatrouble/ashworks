#!/usr/bin/env bash
# Regenerate expected fingerprints for the fabricated cli-config corpus.
#
# Replays every kept case in tests/fabricated/cli-config/cases through the
# reference mxmlc (binary SDK, never ant-built) and rewrites expect.json.
# Usage: tests/fabricated/cli-config/rebless.sh [--case <id>]...
#
# Stability: like the blessed corpus (tests/collect_blessed.sh), the
# reference compiler has rare nondeterministic runs (JVM-order noise and
# rarer content flakes: ~1/50 link-report odd modes were observed while
# building this area). Each case is therefore fingerprinted up to 3 times
# and the majority fingerprint is blessed; a case with no majority fails
# loudly instead of blessing a flake.
set -u
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
CASES="$ROOT/tests/fabricated/cli-config/cases"
GEN="$ROOT/tests/fabricated/cli-config/gen"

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
run_one() {
  cid="$1"
  base="$2"
  python3 - "$CASES/$cid" "$base" "$GEN" <<'PYEOF'
import json, sys
from pathlib import Path
sys.path.insert(0, sys.argv[3])
from common import compile_case, default_command
import os
case_dir, base, flex = Path(sys.argv[1]), Path(sys.argv[2]), None
flex = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
fps = []
for tag in ("a", "b", "c"):
    work = base / tag
    fp = compile_case(case_dir, work, flex)
    meta = json.loads((case_dir / "case.json").read_text(encoding="utf-8"))
    fp["command"] = default_command(meta)
    # command is stable by construction; compare the rest
    # swf_abc_sha256 excluded from the majority key: names-only/debug
    # cases carry run-varying ABC path/gen-name strings by design.
    key = json.dumps({k: v for k, v in fp.items() if k not in ("command", "swf_abc_sha256")}, sort_keys=True)
    fps.append((key, fp))
    # early exit on two agreeing runs
    keys = [k for k, _ in fps]
    if len(keys) >= 2 and keys[0] == keys[1]:
        break
keys = [k for k, _ in fps]
winner = None
for k, fp in fps:
    if keys.count(k) >= 2:
        winner = fp
        break
if winner is None:
    print(json.dumps({"stable": False, "modes": len(set(keys))}))
    sys.exit(3)
(case_dir / "expect.json").write_text(json.dumps(winner, indent=1) + "\n", encoding="utf-8")
print(json.dumps({"stable": True, "exit": winner["exit"], "tags": len(winner["swf_tags"])}))
PYEOF
}
fail=0
for cid in "${only[@]}"; do
  [ "$cid" = "cases.tsv" ] && continue
  [ -d "$CASES/$cid" ] || { echo "MISS $cid" >&2; continue; }
  base="$(mktemp -d "${TMPDIR:-/tmp}/rebless-XXXXXX")"
  if run_one "$cid" "$base" >/dev/null 2>&1; then
    n=$((n + 1))
  else
    echo "FAIL $cid (no majority fingerprint)" >&2
    fail=1
  fi
  rm -rf "$base"
done
[ "$fail" -eq 0 ] || exit 1
echo "reblessed $n cases"
