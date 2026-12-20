#!/usr/bin/env bash
# bench-suite/scripts/run.sh — end-to-end wall-time + peak-RSS harness:
# compiles a fixed small input set with (a) this repo's release
# `ashworks-compat mxmlc` and (b) the reference `$FLEX_HOME/bin/mxmlc`, N times
# each after a warmup, and writes machine-readable results.
#
# Usage:
#   crates/bench-suite/scripts/run.sh [--reps N] [--warmup N]
#                                     [--out DIR] [--only CASE]
#
# Env overrides: FLEX_HOME (default /home/user/Applications/apache-flex-sdk-4.16.1-bin),
#   PORT_BIN (default <repo>/target/release/ashworks-compat), SKIP_BUILD=1
#   (reuse PORT_BIN as-is), BENCH_TIMEOUT_SECS (default 180 per run).
#
# Outputs (under --out, default /tmp/opencode/bench):
#   runs.tsv      one row per timed run: case, tool, rep, exit, wall_s,
#                 rss_kb, swf_bytes (+ warmup rows, rep 0)
#   summary.tsv   per case/tool: median/min/max wall, median/max RSS
#   summary.json  same aggregates + run metadata (machine-readable)
#   logs/         combined stdout+stderr per run; work/ staged inputs
#
# Sequential by design (parallel runs would distort wall time). Plain
# POSIX-style bash (no arrays, no [[ ]]) so the body stays fish-safe.
# Note: the reference's CSS/media path initializes AWT and needs a
# valid DISPLAY; on headless boxes run under Xvfb, e.g.
#   Xvfb :210 -screen 0 1024x768x24 +extension GLX +render &
#   env -u WAYLAND_DISPLAY DISPLAY=:210 bash crates/bench-suite/scripts/run.sh
set -u

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)

REPS=5
WARMUP=1
OUT=/tmp/opencode/bench
ONLY=""
TIMEOUT_SECS=${BENCH_TIMEOUT_SECS:-180}

while [ $# -gt 0 ]; do
  case "$1" in
    --reps) REPS=$2; shift 2 ;;
    --warmup) WARMUP=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    --only) ONLY=$2; shift 2 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

FLEX_HOME=${FLEX_HOME:-/home/user/Applications/apache-flex-sdk-4.16.1-bin}
PORT_BIN=${PORT_BIN:-$REPO/target/release/ashworks-compat}
REF_BIN="$FLEX_HOME/bin/mxmlc"
PLAYERGLOBAL_HOME=${PLAYERGLOBAL_HOME:-$FLEX_HOME/frameworks/libs/player}

if [ ! -x "$REF_BIN" ]; then
  echo "reference mxmlc not executable: $REF_BIN (set FLEX_HOME)" >&2
  exit 2
fi
if [ -z "${SKIP_BUILD:-}" ]; then
  echo "building flex-sdk-cli (ashworks-compat binary, release)..." >&2
  (CDPATH= cd -- "$REPO" && cargo build --release -p flex-sdk-cli) || exit 1
fi
if [ ! -x "$PORT_BIN" ]; then
  echo "port binary not executable: $PORT_BIN" >&2
  exit 2
fi

mkdir -p "$OUT/logs" "$OUT/work"
RUNS="$OUT/runs.tsv"
printf "case\ttool\trep\tkind\texit\twall_s\trss_kb\tswf_bytes\n" > "$RUNS"

# Case table: name<TAB>mode<TAB>srcdir<TAB>entry
# mode=blessed: copy the single entry file from the SDK source tree.
# mode=dir:     copy the whole fabricated case directory (minus *.json).
CASES=$REPO/crates/bench-suite/scripts/cases.tsv
if [ ! -f "$CASES" ]; then
  echo "missing case table: $CASES (see crates/bench-suite/scripts/cases.tsv)" >&2
  exit 2
fi

# run_one TOOL CASEDIR ENTRY LABEL REP KIND
run_one() {
  _ro_tool=$1; _ro_dir=$2; _ro_entry=$3; _ro_label=$4; _ro_rep=$5; _ro_kind=$6
  rm -f "$_ro_dir/output.swf" "$_ro_dir/link-report.xml"
  _ro_time="$OUT/time-$_ro_label.tmp"
  _ro_log="$OUT/logs/$_ro_label.log"
  if [ "$_ro_tool" = "port" ]; then
    (CDPATH= cd -- "$_ro_dir" && timeout "$TIMEOUT_SECS" /usr/bin/time -v -o "$_ro_time" \
      env FLEX_HOME="$FLEX_HOME" PLAYERGLOBAL_HOME="$PLAYERGLOBAL_HOME" \
      "$PORT_BIN" mxmlc --flexlib "$FLEX_HOME/frameworks" \
      -link-report=link-report.xml -output=output.swf "$_ro_entry" > "$_ro_log" 2>&1)
    _ro_rc=$?
  else
    (CDPATH= cd -- "$_ro_dir" && timeout "$TIMEOUT_SECS" /usr/bin/time -v -o "$_ro_time" \
      env PLAYERGLOBAL_HOME="$PLAYERGLOBAL_HOME" \
      "$REF_BIN" -link-report=link-report.xml -output=output.swf "$_ro_entry" > "$_ro_log" 2>&1)
    _ro_rc=$?
  fi
  _ro_wall=$(awk '/Elapsed \(wall clock\) time/ {print $NF}' "$_ro_time" 2>/dev/null \
    | awk -F: '{s = (NF == 3) ? ($1 * 3600) + ($2 * 60) + $3 : ($1 * 60) + $2; printf "%.3f", s}')
  _ro_rss=$(awk '/Maximum resident set size \(kbytes\)/ {print $NF}' "$_ro_time" 2>/dev/null)
  [ -n "$_ro_wall" ] || _ro_wall=0
  [ -n "$_ro_rss" ] || _ro_rss=0
  if [ -f "$_ro_dir/output.swf" ]; then
    _ro_swf=$(stat -c%s "$_ro_dir/output.swf")
  else
    _ro_swf=0
  fi
  printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" \
    "$_ro_case" "$_ro_tool" "$_ro_rep" "$_ro_kind" "$_ro_rc" "$_ro_wall" "$_ro_rss" "$_ro_swf" >> "$RUNS"
  echo "  $_ro_tool rep=$_ro_rep kind=$_ro_kind exit=$_ro_rc wall=${_ro_wall}s rss_kb=$_ro_rss swf=$_ro_swf" >&2
}

while IFS="$(printf '\t')" read -r _case _mode _srcdir _entry; do
  case "$_case" in
    ''|'#'*) continue ;;
  esac
  if [ -n "$ONLY" ] && [ "$ONLY" != "$_case" ]; then
    continue
  fi
  _ro_case=$_case
  case "$_srcdir" in
    /*) ;;
    *) _srcdir="$REPO/$_srcdir" ;;
  esac
  echo "case: $_case (entry=$_entry)" >&2
  _cdir="$OUT/work/$_case"
  rm -rf "$_cdir"
  mkdir -p "$_cdir"
  if [ "$_mode" = "blessed" ]; then
    cp "$_srcdir/$_entry" "$_cdir/$_entry" || { echo "stage failed for $_case" >&2; continue; }
  else
    cp -R "$_srcdir"/. "$_cdir"/ || { echo "stage failed for $_case" >&2; continue; }
    rm -f "$_cdir/fingerprint.json" "$_cdir/case.json" "$_cdir/expect.json"
  fi

  _r=0
  while [ "$_r" -lt "$WARMUP" ]; do
    run_one port "$_cdir" "$_entry" "$_case-port-warm" 0 warmup
    run_one ref "$_cdir" "$_entry" "$_case-ref-warm" 0 warmup
    _r=$((_r + 1))
  done
  _r=1
  while [ "$_r" -le "$REPS" ]; do
    run_one port "$_cdir" "$_entry" "$_case-port-$_r" "$_r" timed
    run_one ref "$_cdir" "$_entry" "$_case-ref-$_r" "$_r" timed
    _r=$((_r + 1))
  done
done < "$CASES"

echo "aggregating..." >&2
python3 - "$RUNS" "$OUT" "$FLEX_HOME" "$PORT_BIN" "$REPS" "$WARMUP" <<'PYEOF'
import json, platform, statistics, sys
from datetime import datetime, timezone

runs_path, out, flex_home, port_bin, reps, warmup = sys.argv[1:7]
rows = []
with open(runs_path) as fh:
    header = fh.readline().rstrip("\n").split("\t")
    for line in fh:
        parts = line.rstrip("\n").split("\t")
        if len(parts) == len(header):
            rows.append(dict(zip(header, parts)))

groups = {}
for row in rows:
    if row["kind"] != "timed":
        continue
    groups.setdefault((row["case"], row["tool"]), []).append(row)

def agg(rs, key):
    vals = sorted(float(r[key]) for r in rs)
    return {
        "median": statistics.median(vals),
        "min": vals[0],
        "max": vals[-1],
    }

summary = []
for (case, tool), rs in sorted(groups.items()):
    entry = {
        "case": case,
        "tool": tool,
        "n": len(rs),
        "exits": sorted({int(r["exit"]) for r in rs}),
        "swf_bytes": sorted({int(r["swf_bytes"]) for r in rs}),
        "wall_s": agg(rs, "wall_s"),
        "rss_kb": agg(rs, "rss_kb"),
    }
    summary.append(entry)
    print("%-18s %-5s n=%d exit=%s wall_med=%.3fs wall_min=%.3fs wall_max=%.3fs rss_med_kb=%d rss_max_kb=%d" % (
        case, tool, entry["n"], entry["exits"],
        entry["wall_s"]["median"], entry["wall_s"]["min"], entry["wall_s"]["max"],
        entry["rss_kb"]["median"], entry["rss_kb"]["max"]))

with open(out + "/summary.tsv", "w") as fh:
    fh.write("case\ttool\tn\texits\twall_med_s\twall_min_s\twall_max_s\trss_med_kb\trss_max_kb\tswf_bytes\n")
    for e in summary:
        fh.write("%s\t%s\t%d\t%s\t%.3f\t%.3f\t%.3f\t%d\t%d\t%s\n" % (
            e["case"], e["tool"], e["n"], ",".join(str(x) for x in e["exits"]),
            e["wall_s"]["median"], e["wall_s"]["min"], e["wall_s"]["max"],
            e["rss_kb"]["median"], e["rss_kb"]["max"],
            ",".join(str(x) for x in e["swf_bytes"])))

doc = {
    "generated_at": datetime.now(timezone.utc).isoformat(),
    "host": platform.node(),
    "flex_home": flex_home,
    "port_bin": port_bin,
    "reps": int(reps),
    "warmup": int(warmup),
    "cases": summary,
}
with open(out + "/summary.json", "w") as fh:
    json.dump(doc, fh, indent=1, sort_keys=True)
    fh.write("\n")
print("wrote %s/summary.tsv and %s/summary.json" % (out, out))
PYEOF
