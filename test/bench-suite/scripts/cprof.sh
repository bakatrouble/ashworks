#!/usr/bin/env bash
# cprof.sh — compiler-profile harness.
#
# Runs a fixed workload set through the release CLIs with
# `-benchmark -benchmark-compiler-details=5` (per-stage + per-source
# marks from flex-compiler-core's Benchmark hooks), records wall/RSS
# per rep, hashes every output artifact, and aggregates the stage
# marks into stages.tsv + summary.json.
#
# Usage:
#   test/bench-suite/scripts/cprof.sh [--bin-dir DIR] [--out DIR]
#                                     [--reps N] [--only CASE] [--jobs N]
#
# Env: FLEX_HOME (bin SDK, default ~/Applications/apache-flex-sdk-4.16.1-bin),
#   SDT_XFL (default ~/tmp/sdt-roundtrip/SDT.xfl), REPO_SRC (SDK source
#   checkout, default <repo>/apache-flex-sdk-4.16.1-src).
# Timed comparisons need a quiet, dedicated host (same-host
# deltas only); this box is for correctness/hash checks.
# Sequential by design.
# POSIX-style sh (fish-safe); python3 does aggregation.
set -u

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)

BIN_DIR=""
OUT="${TMPDIR:-/tmp}/cprof"
REPS=3
ONLY=""
JOBS=""

while [ $# -gt 0 ]; do
  case "$1" in
    --bin-dir) BIN_DIR=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    --reps) REPS=$2; shift 2 ;;
    --only) ONLY=$2; shift 2 ;;
    --jobs) JOBS=$2; shift 2 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

[ -n "$BIN_DIR" ] || BIN_DIR="$REPO/target/release"
FLEX_HOME=${FLEX_HOME:-"$HOME/Applications/apache-flex-sdk-4.16.1-bin"}
REPO_SRC=${REPO_SRC:-$REPO/apache-flex-sdk-4.16.1-src}
SDT_XFL=${SDT_XFL:-"$HOME/tmp/sdt-roundtrip/SDT.xfl"}
MXMLC="$BIN_DIR/ashworks-compat"
COMPC="$BIN_DIR/ashworks-compat"
FLEX="$BIN_DIR/flex"
for b in "$MXMLC" "$COMPC" "$FLEX"; do
  [ -x "$b" ] || { echo "missing binary: $b" >&2; exit 2; }
done

mkdir -p "$OUT/logs" "$OUT/work" "$OUT/out"
RUNS="$OUT/runs.tsv"
printf "case\trep\texit\twall_s\tuser_s\tsys_s\trss_kb\tartifact\tsha256\tbytes\n" > "$RUNS"

# run_case CASE WORKDIR ARTIFACT -- CMD...
run_case() {
  _case=$1; _dir=$2; _art=$3; shift 3
  [ -n "$ONLY" ] && [ "$ONLY" != "$_case" ] && return 0
  _rep=1
  while [ "$_rep" -le "$REPS" ]; do
    rm -f "$_dir/$_art"
    _t="$OUT/time-$_case-$_rep.tmp"
    _log="$OUT/logs/$_case-r$_rep.log"
    if [ -x /usr/bin/time ]; then
      (CDPATH= cd -- "$_dir" && timeout 600 /usr/bin/time -v -o "$_t" "$@" > "$_log" 2>&1)
    else
      (CDPATH= cd -- "$_dir" && timeout 600 python3 "$SCRIPT_DIR/timewrap.py" "$_t" -- "$@" > "$_log" 2>&1)
    fi
    _rc=$?
    _wall=$(awk '/Elapsed \(wall clock\) time/ {print $NF}' "$_t" 2>/dev/null \
      | awk -F: '{s = (NF == 3) ? ($1 * 3600) + ($2 * 60) + $3 : ($1 * 60) + $2; printf "%.3f", s}')
    _user=$(awk '/User time/ {print $NF}' "$_t" 2>/dev/null)
    _sys=$(awk '/System time/ {print $NF}' "$_t" 2>/dev/null)
    _rss=$(awk '/Maximum resident set size/ {print $NF}' "$_t" 2>/dev/null)
    [ -n "$_wall" ] || _wall=0; [ -n "$_user" ] || _user=0
    [ -n "$_sys" ] || _sys=0; [ -n "$_rss" ] || _rss=0
    if [ -f "$_dir/$_art" ]; then
      _sha=$(sha256sum "$_dir/$_art" | awk '{print $1}')
      _bytes=$(stat -c%s "$_dir/$_art")
      cp "$_dir/$_art" "$OUT/out/$_case-r$_rep-$(basename "$_art")"
    else
      _sha="-"; _bytes=0
    fi
    printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" \
      "$_case" "$_rep" "$_rc" "$_wall" "$_user" "$_sys" "$_rss" "$_art" "$_sha" "$_bytes" >> "$RUNS"
    echo "  $_case rep=$_rep exit=$_rc wall=${_wall}s rss_kb=$_rss sha=${_sha}" >&2
    _rep=$((_rep + 1))
  done
}

BENCH="-benchmark -benchmark-compiler-details=5"
[ -n "$JOBS" ] && BENCH="$BENCH -jobs=$JOBS"

# hello-world (blessed SDK basicTests)
_d="$OUT/work/hello-world"; mkdir -p "$_d"
cp "$REPO_SRC/frameworks/tests/basicTests/spark/views/HelloWorld.mxml" "$_d/" 2>/dev/null
run_case hello-world "$_d" output.swf env FLEX_HOME="$FLEX_HOME" "$MXMLC" mxmlc --flexlib "$FLEX_HOME/frameworks" $BENCH -link-report=link-report.xml -output=output.swf HelloWorld.mxml

# mxml-button
_d="$OUT/work/mxml-button"; mkdir -p "$_d"
cp "$REPO_SRC/frameworks/tests/basicTests/spark/views/ButtonTests.mxml" "$_d/" 2>/dev/null
run_case mxml-button "$_d" output.swf env FLEX_HOME="$FLEX_HOME" "$MXMLC" mxmlc --flexlib "$FLEX_HOME/frameworks" $BENCH -link-report=link-report.xml -output=output.swf ButtonTests.mxml

# as3-closures (fabricated dir)
_d="$OUT/work/as3-closures"; rm -rf "$_d"; mkdir -p "$_d"
cp -R "$REPO/tests/fabricated/as3/cases/as3-v-closures-00/." "$_d/" 2>/dev/null
rm -f "$_d/fingerprint.json" "$_d/case.json" "$_d/expect.json"
run_case as3-closures "$_d" output.swf env FLEX_HOME="$FLEX_HOME" "$MXMLC" mxmlc --flexlib "$FLEX_HOME/frameworks" $BENCH -link-report=link-report.xml -output=output.swf As3vclosures00.as

# fxg-app (fabricated dir)
_d="$OUT/work/fxg-app"; rm -rf "$_d"; mkdir -p "$_d"
cp -R "$REPO/tests/fabricated/css-media/cases/cm-v-fxg-00/." "$_d/" 2>/dev/null
rm -f "$_d/fingerprint.json" "$_d/case.json" "$_d/expect.json"
run_case fxg-app "$_d" output.swf env FLEX_HOME="$FLEX_HOME" "$MXMLC" mxmlc --flexlib "$FLEX_HOME/frameworks" $BENCH -link-report=link-report.xml -output=output.swf Main.mxml

# compc-lib: small AS3 library SWC (exercises compc + swc writer)
_d="$OUT/work/compc-lib"; rm -rf "$_d"; mkdir -p "$_d/src"
printf 'package { public class LibA { public function LibA() {} public function f():int { return 1; } } }\n' > "$_d/src/LibA.as"
printf 'package { public class LibB { public function LibB() {} public function g():String { var a:LibA = new LibA(); return "" + a.f(); } } }\n' > "$_d/src/LibB.as"
run_case compc-lib "$_d" lib.swc env FLEX_HOME="$FLEX_HOME" "$COMPC" compc --flexlib "$FLEX_HOME/frameworks" $BENCH -source-path+=src -include-sources src -output=lib.swc

# sample-xfl (modern flex build; loose dir or .xfl archive)
if [ -e "$SDT_XFL" ]; then
  _d="$OUT/work/sample-xfl"; rm -rf "$_d"; mkdir -p "$_d"
  if [ -d "$SDT_XFL" ]; then
    cp -R "$SDT_XFL" "$_d/Sample.xfl"
  else
    cp "$SDT_XFL" "$_d/Sample.xfl"
  fi
  run_case sample-xfl "$_d" Sample.swf env FLEX_HOME="$FLEX_HOME" "$FLEX" build --flexlib "$FLEX_HOME/frameworks" --benchmark -o Sample.swf Sample.xfl
else
  echo "skip sample-xfl: $SDT_XFL missing" >&2
fi

python3 - "$OUT" "$FLEX_HOME" "$BIN_DIR" <<'PYEOF'
import json, platform, re, statistics, sys
from collections import defaultdict
from datetime import datetime, timezone

out, flex_home, bin_dir = sys.argv[1:4]
rows = []
with open(out + "/runs.tsv") as fh:
    header = fh.readline().rstrip("\n").split("\t")
    for line in fh:
        parts = line.rstrip("\n").split("\t")
        if len(parts) == len(header):
            rows.append(dict(zip(header, parts)))

groups = defaultdict(list)
for r in rows:
    groups[r["case"]].append(r)

def med(rs, k):
    return statistics.median(sorted(float(r[k]) for r in rs))

summary = []
stage_rows = []
for case in sorted(groups):
    rs = groups[case]
    summary.append({
        "case": case, "n": len(rs),
        "exits": sorted({int(r["exit"]) for r in rs}),
        "wall_med_s": med(rs, "wall_s"), "wall_min_s": min(float(r["wall_s"]) for r in rs),
        "user_med_s": med(rs, "user_s"), "sys_med_s": med(rs, "sys_s"),
        "rss_med_kb": med(rs, "rss_kb"), "rss_max_kb": max(int(r["rss_kb"]) for r in rs),
        "sha256": sorted({r["sha256"] for r in rs}),
        "bytes": sorted({int(r["bytes"]) for r in rs}),
        "parallel_eff": (med(rs, "user_s") + med(rs, "sys_s")) / med(rs, "wall_s") if med(rs, "wall_s") > 0 else None,
    })
    # Stage marks from rep-1 log: coarse "Compiling phase X... Nms" and
    # per-source "Compiling <src>, phase <p>... Nms" (details>4).
    coarse = defaultdict(lambda: [0, 0.0, 0.0])
    persrc = defaultdict(lambda: [0, 0.0, 0.0])
    totals = []
    try:
        log = open(f"{out}/logs/{case}-r1.log").read()
    except OSError:
        log = ""
    for m in re.finditer(r"Compiling phase (\S+?)\.\.\. (\d+)ms", log):
        e = coarse[m.group(1)]; e[0] += 1; e[1] += int(m.group(2)); e[2] = max(e[2], int(m.group(2)))
    for m in re.finditer(r"Compiling (.+?), phase (\S+?)\.\.\. (\d+)ms", log):
        e = persrc[m.group(2)]; e[0] += 1; e[1] += int(m.group(3)); e[2] = max(e[2], int(m.group(3)))
        totals.append((int(m.group(3)), m.group(1), m.group(2)))
    for phase, (n, tot, mx) in sorted(coarse.items()):
        stage_rows.append((case, "coarse", phase, n, tot, mx))
    for phase, (n, tot, mx) in sorted(persrc.items()):
        stage_rows.append((case, "per-source", phase, n, tot, mx))
    summary[-1]["top_sources"] = [
        {"ms": ms, "source": s, "phase": p} for ms, s, p in sorted(totals, reverse=True)[:10]
    ]
    summary[-1]["coarse_ms"] = {k: {"n": v[0], "sum": v[1], "max": v[2]} for k, v in coarse.items()}
    summary[-1]["per_source_ms"] = {k: {"n": v[0], "sum": v[1], "max": v[2]} for k, v in persrc.items()}

with open(out + "/stages.tsv", "w") as fh:
    fh.write("case\tkind\tphase\tn\tsum_ms\tmax_ms\n")
    for r in stage_rows:
        fh.write("%s\t%s\t%s\t%d\t%.0f\t%.0f\n" % r)

with open(out + "/summary.tsv", "w") as fh:
    fh.write("case\tn\texits\twall_med_s\twall_min_s\tuser_med_s\tsys_med_s\trss_med_kb\trss_max_kb\tbytes\tsha256\n")
    for e in summary:
        fh.write("%s\t%d\t%s\t%.3f\t%.3f\t%.3f\t%.3f\t%.0f\t%d\t%s\t%s\n" % (
            e["case"], e["n"], ",".join(str(x) for x in e["exits"]),
            e["wall_med_s"], e["wall_min_s"], e["user_med_s"], e["sys_med_s"],
            e["rss_med_kb"], e["rss_max_kb"],
            ",".join(str(x) for x in e["bytes"]), ",".join(e["sha256"])))

doc = {"generated_at": datetime.now(timezone.utc).isoformat(), "host": platform.node(),
       "flex_home": flex_home, "bin_dir": bin_dir, "cases": summary}
with open(out + "/summary.json", "w") as fh:
    json.dump(doc, fh, indent=1, sort_keys=True); fh.write("\n")
for e in summary:
    print("%-14s exit=%s wall_med=%.3fs eff=%s bytes=%s" % (
        e["case"], e["exits"], e["wall_med_s"],
        ("%.2f" % e["parallel_eff"]) if e["parallel_eff"] else "-", e["bytes"]))
print("wrote %s/summary.tsv, stages.tsv, summary.json" % out)
PYEOF
