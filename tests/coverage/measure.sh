#!/usr/bin/env bash
# Measure reference-compiler coverage with JaCoCo.
#
# Runs every case in a corpus file (default tests/corpus.tsv, the blessed
# cases, invoked exactly like tests/collect_blessed.sh: basename staged in a
# fresh workdir, `mxmlc -link-report=... -output=... <base>`) plus every
# .as/.mxml sample in a cases directory (default ~/tmp/flex-samples/as3),
# each into its own JaCoCo exec file, then merges them and renders a report
# with the JaCoCo CLI.
#
# Usage:
#   tests/coverage/measure.sh [--corpus FILE] [--cases DIR]
#                             [--exec-dir DIR] [--out DIR]
#                             [--jacoco DIR] [--java BIN]
#
# Defaults measure the full baseline (50 corpus cases + 42 samples).
# Prints the machine-readable per-package CSV path on the last stdout line
# (tests/coverage/baseline.csv); progress goes to stderr.
#
# Env fallbacks: FLEX_HOME, FLEX_SDK_SRC, FLEX_SAMPLES_DIR, JACOCO_HOME, JAVA_COV.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
EXEC_DIR="${TMPDIR:-/tmp}/cov/exec"
OUT="${TMPDIR:-/tmp}/cov"
JACOCO_HOME="${JACOCO_HOME:-$HOME/tmp/coverage/jacoco-0.8.16}"
JAVA_COV="${JAVA_COV:-/usr/lib/jvm/java-8-openjdk/jre/bin/java}"

# Parse flags (kept simple; each flag takes the next word).
CORPUS_FILE="$ROOT/tests/corpus.tsv"
CASES_DIR="${FLEX_SAMPLES_DIR:-$HOME/tmp/flex-samples/as3}"
while [ $# -gt 0 ]; do
  case "$1" in
    --corpus) CORPUS_FILE="$2"; shift 2;;
    --cases) CASES_DIR="$2"; shift 2;;
    --exec-dir) EXEC_DIR="$2"; shift 2;;
    --out) OUT="$2"; shift 2;;
    --jacoco) JACOCO_HOME="$2"; shift 2;;
    --java) JAVA_COV="$2"; shift 2;;
    *) echo "unknown flag: $1" >&2; exit 2;;
  esac
done
FLEX_HOME="${FLEX_HOME:-"$HOME/Applications/apache-flex-sdk-4.16.1-bin"}"
export FLEX_HOME
export PLAYERGLOBAL_HOME="$FLEX_HOME/frameworks/libs/player"
SDK_SRC="${FLEX_SDK_SRC:-$ROOT/apache-flex-sdk-4.16.1-src}"
COVER="$ROOT/tests/coverage"
WRAP="$COVER/mxmlc-jacoco.sh"
AGENT="$JACOCO_HOME/lib/jacocoagent.jar"
CLI="$JACOCO_HOME/lib/jacococli.jar"

[ -x "$JAVA_COV" ] || { echo "no JVM at $JAVA_COV" >&2; exit 2; }
[ -f "$AGENT" ] || { echo "no JaCoCo agent at $AGENT" >&2; exit 2; }
[ -f "$CLI" ] || { echo "no JaCoCo CLI at $CLI" >&2; exit 2; }
export JACOCO_AGENT="$AGENT"
export JAVA_COV

WORK="$OUT/work"
mkdir -p "$EXEC_DIR" "$OUT" "$WORK"
RUNS="$OUT/runs.tsv"
printf 'tag\texit\tstdout_bytes\tstderr_bytes\tstdout_norm_sha256\tstderr_norm_sha256\n' >"$RUNS"

# Same normalization as tests/collect_blessed.sh: mask build paths,
# volatile mod/size attributes, trailing whitespace.
norm_sha() {
  python3 - "$1" "$2" "$3" "$4" <<'PYEOF'
import hashlib, re, sys
text, work, flex, ws = open(sys.argv[1], errors="replace").read(), sys.argv[2], sys.argv[3], sys.argv[4]
text = text.replace("\r\n", "\n")
text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>").replace(ws, "<WORKSPACE>")
text = re.sub(r'mod="\d+"', 'mod="<MOD>"', text)
text = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", text)
lines = [ln.rstrip() for ln in text.split("\n")]
s = "\n".join(lines)
while s.endswith("\n\n"):
    s = s[:-1]
if s and not s.endswith("\n"):
    s += "\n"
print(hashlib.sha256(s.encode()).hexdigest())
PYEOF
}

# Stage one .as sample: if it declares exactly one public class/interface,
# compile a copy under that name (mxmlc demands filename == classname);
# otherwise compile the original name. Harness imports (com.adobe.test.*)
# are satisfied from sibling samples staged under package dirs.
stage_sample() {
  src="$1"; dir="$2"
  cp "$src" "$dir/"
  base="$(basename "$src")"
  case "$src" in
    *.mxml) printf '%s' "$base"; return;;
  esac
  names="$(grep -o -E 'public[[:space:]]+(dynamic[[:space:]]+|final[[:space:]]+)?(class|interface)[[:space:]]+[A-Za-z0-9_]+' "$src" \
    | grep -o -E '[A-Za-z0-9_]+$' | sort -u)"
  main="$base"
  if [ "$(printf '%s\n' "$names" | grep -c .)" = "1" ]; then
    main="$names.as"
    [ "$main" = "$base" ] || cp "$src" "$dir/$main"
  fi
  # Satisfy `import com.adobe.test.X` / `com.adobe.serialization.json.Y`
  # from sibling samples in the same cases dir.
  for pkg in com.adobe.test com.adobe.serialization.json com.adobe.utils; do
    if grep -q -E "^import[[:space:]]+$pkg" "$src"; then
      pdir="$dir/$(printf '%s' "$pkg" | tr . /)"
      mkdir -p "$pdir"
      for sib in "$CASES_DIR"/*.as; do
        [ -f "$sib" ] || continue
        cls="$(grep -o -m1 -E 'public[[:space:]]+(dynamic[[:space:]]+|final[[:space:]]+)?(class|interface)[[:space:]]+[A-Za-z0-9_]+' "$sib" | grep -o -E '[A-Za-z0-9_]+$' || true)"
        spkg="$(grep -o -m1 -E '^package[[:space:]]+[A-Za-z0-9_.]+' "$sib" | awk '{print $2}' || true)"
        if [ "$spkg" = "$pkg" ] && [ -n "$cls" ]; then
          cp "$sib" "$pdir/$cls.as"
        fi
      done
    fi
  done
  printf '%s' "$main"
}

run_mxmlc() {
  tag="$1"; base="$2"; shift 2
  dest="$EXEC_DIR/$tag.exec"
  rm -f "$dest"
  ( cd "$WORK/$tag" && timeout 600 bash "$WRAP" "$dest" \
      "$@" "-link-report=$WORK/$tag/link-report.xml" \
      "-output=$WORK/$tag/output.swf" "$base" \
      >"$WORK/$tag/stdout.txt" 2>"$WORK/$tag/stderr.txt" </dev/null )
  rc=$?
  rm -f "$dest.tmp"
  so=$(wc -c <"$WORK/$tag/stdout.txt"); se=$(wc -c <"$WORK/$tag/stderr.txt")
  nso=$(norm_sha "$WORK/$tag/stdout.txt" "$WORK/$tag" "$FLEX_HOME" "$ROOT")
  nse=$(norm_sha "$WORK/$tag/stderr.txt" "$WORK/$tag" "$FLEX_HOME" "$ROOT")
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$tag" "$rc" "$so" "$se" "$nso" "$nse" >>"$RUNS"
  if [ ! -f "$dest" ]; then
    echo "WARN: no exec for $tag (exit $rc)" >&2
  fi
}

count=0
if [ -n "$CORPUS_FILE" ]; then
  while IFS=$'\t' read -r name tier kind src flags; do
    case "$name" in ''|'#'*) continue;; esac
    [ -f "$SDK_SRC/$src" ] || { echo "MISS corpus $name ($src)" >&2; continue; }
    rm -rf "$WORK/corpus-$name"; mkdir -p "$WORK/corpus-$name"
    # Multi-file staging plan (corpus.tsv root:/sib:/pkg: flags), same
    # rules as tests/collect_blessed.sh (src<TAB>dest lines, dests must
    # stay inside the workdir, every sib glob must match).
    staged_rel="$(basename "$src")"
    root_prefix=""
    sp_args=()
    oldifs="$IFS"; IFS=','
    for flag in $flags; do
      case "$flag" in
        root:*) root_prefix="${flag#root:}" ;;
        sourcepath:*) sp_args+=("-source-path+=${flag#sourcepath:}") ;;
      esac
    done
    IFS="$oldifs"
    if [ -n "$root_prefix" ]; then
      staged_rel="${src#$root_prefix}"
      staged_rel="${staged_rel#/}"
    fi
    src_dir_rel="$(dirname "$src")"
    staged_dir="$(dirname "$staged_rel")"
    [ "$staged_dir" = "." ] && staged_dir=""
    plan="$WORK/corpus-$name.plan"
    : > "$plan"
    printf '%s\t%s\n' "$SDK_SRC/$src" "$staged_rel" >> "$plan"
    oldifs="$IFS"; IFS=','
    for flag in $flags; do
      case "$flag" in
        pkg:*)
          pkgdir="${flag#pkg:}"
          for sib in "$SDK_SRC/$src_dir_rel"/*.fxg; do
            [ -f "$sib" ] || continue
            printf '%s\t%s\n' "$sib" "$pkgdir/$(basename "$sib")" >> "$plan"
          done
          ;;
        sib:*)
          spec="${flag#sib:}"
          glob="${spec%%=*}"; destov=""
          case "$spec" in *=*) destov="${spec#*=}";; esac
          matched_any=0
          for f in "$SDK_SRC/$src_dir_rel"/$glob; do
            [ -f "$f" ] || continue
            matched_any=1
            rel_from="${f#$SDK_SRC/$src_dir_rel/}"
            dest="$(python3 -c 'import posixpath,sys
staged,rel,ov,base=sys.argv[1:5]
joined=posixpath.normpath(posixpath.join(staged,ov,base)) if ov else posixpath.normpath(posixpath.join(staged,rel))
assert not joined.startswith(".."), joined
print(joined)' "$staged_dir" "$rel_from" "$destov" "$(basename "$f")")" \
              || { echo "FAIL corpus $name: sib:$spec dest escapes workdir" >&2; exit 2; }
            printf '%s\t%s\n' "$f" "$dest" >> "$plan"
          done
          [ "$matched_any" -eq 1 ] || { echo "FAIL corpus $name: sib:$spec matched nothing" >&2; exit 2; }
          ;;
        asset:*)
          spec="${flag#asset:}"
          asrc="${spec%%=*}"; adest="$asrc"
          case "$spec" in *=*) adest="${spec#*=}";; *) adest="$(basename "$asrc")";; esac
          [ -f "$ROOT/tests/assets/$asrc" ] || { echo "FAIL corpus $name: asset:$asrc not found" >&2; exit 2; }
          printf '%s\t%s\n' "$ROOT/tests/assets/$asrc" "$adest" >> "$plan"
          ;;
      esac
    done
    IFS="$oldifs"
    while IFS=$'\t' read -r p_src p_dest; do
      mkdir -p "$WORK/corpus-$name/$(dirname "$p_dest")"
      cp "$p_src" "$WORK/corpus-$name/$p_dest"
    done < "$plan"
    run_mxmlc "corpus-$name" "$staged_rel" "${sp_args[@]}"
    count=$((count + 1))
  done <"$CORPUS_FILE"
fi
if [ -n "$CASES_DIR" ] && [ -d "$CASES_DIR" ]; then
  for src in "$CASES_DIR"/*.as "$CASES_DIR"/*.mxml; do
    [ -f "$src" ] || continue
    stem="$(basename "$src" | sed 's/\.[^.]*$//')"
    rm -rf "$WORK/as3-$stem"; mkdir -p "$WORK/as3-$stem"
    main="$(stage_sample "$src" "$WORK/as3-$stem")"
    run_mxmlc "as3-$stem" "$main"
    count=$((count + 1))
  done
fi
echo "ran $count cases" >&2

ls "$EXEC_DIR"/*.exec >/dev/null 2>&1 || { echo "no exec files" >&2; exit 1; }
"$JAVA_COV" -jar "$CLI" merge "$EXEC_DIR"/*.exec --destfile "$OUT/merged.exec"

# Classfiles: the compiler jars (third-party forks and the debugger excluded).
CF=()
for j in mxmlc asc fxgutils swfutils flex-compiler-oem flex-messaging-common \
         copylocale digest fcsh optimizer swcdepends; do
  CF+=(--classfiles "$FLEX_HOME/lib/$j.jar")
done
# Sources for HTML highlighting: the matching java roots.
SF=()
for m in compiler asc fxgutils swfutils; do
  [ -d "$SDK_SRC/modules/$m/src/java" ] && SF+=(--sourcefiles "$SDK_SRC/modules/$m/src/java")
done
"$JAVA_COV" -jar "$CLI" report "$OUT/merged.exec" "${CF[@]}" "${SF[@]}" \
  --csv "$OUT/jacoco.csv" --xml "$OUT/jacoco.xml" --html "$OUT/html"

python3 "$COVER/summarize.py" --csv "$OUT/jacoco.csv" --xml "$OUT/jacoco.xml" \
  --out "$OUT/package.csv" >"$OUT/tables.md"
cp "$OUT/package.csv" "$COVER/baseline.csv"
printf '%s\n' "$COVER/baseline.csv"
