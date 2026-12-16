#!/usr/bin/env bash
# Bless the golden corpus: run every case in tests/corpus.tsv through the
# BLESSED binary SDK (bin/mxmlc) and store exit code + normalized
# stdout/stderr + normalized link-report + SWF bytes + masked-payload hash.
#
# Blessed reference is NEVER an ant build: FLEX_HOME must point at the
# prebuilt binary SDK (default /home/user/Applications/apache-flex-sdk-4.16.1-bin).
# Usage: bash tests/collect_blessed.sh [--rebless]
#   without flags: only blesses cases missing spec.json (safe to re-run);
#   --rebless: redo every case.
#
# Concordance: link-report `<dep>`/`<script>` order is JVM-run noise
# (canonicalized), but a third, rarer nondeterminism class exists
# (uncharacterized; ~2/50 case-batches show an odd run). Blessing therefore
# requires FIVE mutually-agreeing runs (after canonicalization), collecting
# up to 12 attempts; extras are recorded as bless_flakes in spec.json and
# the odd reports saved as flake-<run>.xml beside the blessed artifacts.
set -u
cd "$(dirname "$0")/.."   # workspace root

FLEX_HOME="${FLEX_HOME:-/home/user/Applications/apache-flex-sdk-4.16.1-bin}"
export FLEX_HOME
# Pin the reference JVM/locale exactly like the Rust harness
# (golden_harness::reference::run_reference): headless AWT so @Embed
# jpg transcoding needs no X11 display, constant identity hash for
# deterministic iteration, C locale.
export SETUP_SH_VMARGS="${SETUP_SH_VMARGS:--Djava.awt.headless=true -XX:+UnlockExperimentalVMOptions -XX:hashCode=2}"
export LC_ALL=C
# Gotcha (reference-build.md §7): no -Denv / env.properties lookup — plain env only.
export PLAYERGLOBAL_HOME="$FLEX_HOME/frameworks/libs/player"
SRC_ROOT="${FLEX_SDK_SRC:-$PWD/apache-flex-sdk-4.16.1-src}"
BLESS_ROOT="$PWD/tests/blessed/cases"
# Pin the case workdir at the reference runner's fixed virtual path
# (`golden_harness::reference::virtual_workdir` = `$TMPDIR/golden-ref`):
# `@Embed` carrier-name hashes are over the *canonical* resolved
# embed path (`AtEmbed.java:362-370`, `LocalFile.java:184-187`), so a
# random bless dir would bake machine/run-specific hash digits (and
# hash-ordered pool/tag emission) into blessed SWFs that no live run
# at the virtual path can reproduce. Bless and live-compare must run
# with the same `$TMPDIR` for the pin to match. Serial use only: the
# directory is wiped per case.
WORK="${TMPDIR:-/tmp}/golden-ref"
mkdir -p "$WORK"
trap 'rm -rf "$WORK"' EXIT

MXMLC="$FLEX_HOME/bin/mxmlc"
[ -x "$MXMLC" ] || { echo "ERROR: $MXMLC not executable (FLEX_HOME=$FLEX_HOME)" >&2; exit 2; }
command -v python3 >/dev/null || { echo "ERROR: python3 required" >&2; exit 2; }

REBLESS=0
[ "${1:-}" = "--rebless" ] && REBLESS=1

# Canonicalize one link-report file (argv: in out work flex ws).
canon_py='import sys, re
def norm(text, work, flex, ws):
    text = text.replace("\r\n", "\n")
    text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>").replace(ws, "<WORKSPACE>")
    text = re.sub(r"mod=\"\d+\"", "mod=\"<MOD>\"", text)
    text = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", text)
    # FXG text-wrapper draws (Java unseeded Random suffixes): mask like
    # golden-harness normalize::mask_fxg_text_hashes (css-media common.py).
    text = re.sub(r"(_Text_?)\d{6,}(?=\.as[\"\x27]|[\"\x27.:\s,)])", "_Text<HASH>", text)
    lines = [ln.rstrip() for ln in text.split("\n")]
    s = "\n".join(lines)
    while s.endswith("\n\n"):
        s = s[:-1]
    if s and not s.endswith("\n"):
        s += "\n"
    return s
def _mask_block(m):
    blk = m.group(0)
    if "<HASH>" in blk:
        blk = re.sub("\\s(size|optimizedsize)=\"\\d+\"", " \\1=\"<SIZE>\"", blk)
    return blk
def canon(text, work, flex, ws):
    s = re.sub(r"<script\b.*?</script>", _mask_block, norm(text, work, flex, ws), flags=re.S)
    out, run = [], []
    def is_dep(line):
        t = line.lstrip()
        return t.startswith("<dep ") and t.rstrip().endswith("/>")
    def flush():
        run.sort()
        out.extend(run)
        run.clear()
    for line in s.split("\n"):
        if is_dep(line):
            run.append(line)
        else:
            flush()
            out.append(line)
    flush()
    s = "\n".join(out)
    spans = [(m.start(), m.end()) for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
    if len(spans) >= 2:
        blocks = sorted(s[a:b] for a, b in spans)
        o, prev = "", 0
        for (a, b), blk in zip(spans, blocks):
            o += s[prev:a] + blk
            prev = b
        s = o + s[prev:]
    return s
inn, outp, work, flex, ws = sys.argv[1:6]
try:
    t = open(inn, errors="replace").read()
except FileNotFoundError:
    t = None
open(outp, "w").write("NONE" if t is None else canon(t, work, flex, ws))'

# Print 5 agreeing run numbers (earliest majority group) or exit 1.
concord_py='import sys, glob, hashlib, os
files = sorted(glob.glob(os.path.join(sys.argv[1], "link-report.*.canon.xml")))
groups = {}
for f in files:
    h = hashlib.sha256(open(f, "rb").read()).hexdigest()
    groups.setdefault(h, []).append(f)
for h, fs in groups.items():
    if len(fs) >= 5:
        runs = sorted(int(os.path.basename(f).split(".")[1]) for f in fs)[:5]
        print(" ".join(map(str, runs)))
        sys.exit(0)
sys.exit(1)'

fail=0
bless_fail=0
while IFS=$'\t' read -r name tier kind src flags; do
  case "$name" in ''|'#'*) continue;; esac
  case_dir="$BLESS_ROOT/$name"
  if [ -f "$case_dir/spec.json" ] && [ "$REBLESS" -eq 0 ]; then
    echo "skip  $name (blessed)"
    continue
  fi
  src_file="$SRC_ROOT/$src"
  [ -f "$src_file" ] || { echo "MISS  $name ($src_file)"; fail=1; continue; }

  mkdir -p "$case_dir"
  base="$(basename "$src")"
  w="$WORK"
  # Multi-file staging plan (corpus.tsv root:/sib:/pkg: flags), same
  # rules as golden_harness::corpus_stage::Case::staged_files:
  #   root:<sdk-rel-prefix> — stage the main source at that depth
  #     under the workdir (compile arg = staged rel path), so `../`
  #     asset references resolve inside the workdir;
  #   sib:<glob>[=<dest-dir>] — files matching <glob> relative to the
  #     source's SDK directory, staged beside the staged source (or
  #     into <dest-dir> relative to the staged source directory);
  #   pkg:<dir> — every .fxg sibling into <dir> under the workdir.
  # The plan (src<TAB>dest lines) is validated once per case; dests
  # must stay inside the workdir and every sib glob must match.
  staged_rel="$base"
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
  plan="$(mktemp "${TMPDIR:-/tmp}/bless-plan-XXXXXX")"
  : > "$plan"
  printf '%s\t%s\n' "$src_file" "$staged_rel" >> "$plan"
  plan_ok=1
  oldifs="$IFS"; IFS=','
  for flag in $flags; do
    case "$flag" in
      pkg:*)
        pkgdir="${flag#pkg:}"
        for sib in "$SRC_ROOT/$src_dir_rel"/*.fxg; do
          [ -f "$sib" ] || continue
          printf '%s\t%s\n' "$sib" "$pkgdir/$(basename "$sib")" >> "$plan"
        done
        ;;
      sib:*)
        spec="${flag#sib:}"
        glob="${spec%%=*}"; destov=""
        case "$spec" in *=*) destov="${spec#*=}";; esac
        matched_any=0
        for f in "$SRC_ROOT/$src_dir_rel"/$glob; do
          [ -f "$f" ] || continue
          matched_any=1
          rel_from="${f#$SRC_ROOT/$src_dir_rel/}"
          dest="$(python3 -c 'import posixpath,sys
staged,rel,ov,base=sys.argv[1:5]
joined=posixpath.normpath(posixpath.join(staged,ov,base)) if ov else posixpath.normpath(posixpath.join(staged,rel))
assert not joined.startswith(".."), joined
print(joined)' "$staged_dir" "$rel_from" "$destov" "$(basename "$f")")" \
            || { echo "FAIL  $name: sib:$spec dest escapes workdir"; plan_ok=0; break; }
          printf '%s\t%s\n' "$f" "$dest" >> "$plan"
        done
        [ "$matched_any" -eq 1 ] || { echo "FAIL  $name: sib:$spec matched nothing"; plan_ok=0; }
        ;;
      asset:*)
        spec="${flag#asset:}"
        asrc="${spec%%=*}"; adest="$asrc"
        case "$spec" in *=*) adest="${spec#*=}";; *) adest="$(basename "$asrc")";; esac
        [ -f "$PWD/tests/assets/$asrc" ] || { echo "FAIL  $name: asset:$asrc not found"; plan_ok=0; }
        printf '%s\t%s\n' "$PWD/tests/assets/$asrc" "$adest" >> "$plan"
        ;;
    esac
  done
  IFS="$oldifs"
  [ "$plan_ok" -eq 1 ] || { echo "FAIL  $name: staging plan invalid"; bless_fail=1; rm -f "$plan"; continue; }
  # Up to 12 mxmlc attempts per bless round; up to 3 bless rounds per case
  # (a rare SWF-level flake can trip the volatile-window cap even when the
  # link-report group agrees — retry the whole round, then fail loudly).
  BLESSED=0
  for round in 1 2 3; do
  # Start clean: no stale artifacts from previous scripts/rounds.
  rm -rf "$w" "$case_dir"/stdout.txt "$case_dir"/stderr.txt \
         "$case_dir"/link-report.xml "$case_dir"/output.swf "$case_dir"/spec.json \
         "$case_dir"/flake-*.xml
  mkdir -p "$w"
  while IFS=$'\t' read -r p_src p_dest; do
    mkdir -p "$w/$(dirname "$p_dest")"
    cp "$p_src" "$w/$p_dest"
  done < "$plan"
  # Up to 12 attempts; stop once 5 runs agree after canonicalization.
  AGREE=""
  ATTEMPTS=0
  for run in $(seq 1 12); do
    rm -f "$w/link-report.xml" "$w/output.swf"
    ( cd "$w" && "$MXMLC" "${sp_args[@]}" "-link-report=$w/link-report.xml" "-output=$w/output.swf" "$staged_rel" \
        >"$w/stdout.$run" 2>"$w/stderr.$run" < /dev/null )
    echo "$?" >"$w/exit.$run"
    [ -f "$w/output.swf" ] && cp "$w/output.swf" "$w/output.$run.swf"
    [ -f "$w/link-report.xml" ] && cp "$w/link-report.xml" "$w/link-report.$run.xml"
    if [ -f "$w/link-report.xml" ]; then
      python3 -c "$canon_py" "$w/link-report.xml" "$w/link-report.$run.canon.xml" "$w" "$FLEX_HOME" "$PWD"
    else
      printf "NONE" >"$w/link-report.$run.canon.xml"
    fi
    ATTEMPTS=$run
    if [ "$run" -ge 5 ] && AGREE="$(python3 -c "$concord_py" "$w")"; then
      break
    fi
  done
  if [ -z "$AGREE" ]; then
    echo "FAIL  $name: no 5 agreeing runs in $ATTEMPTS attempts"
    python3 - "$w" <<'PYEOF'
import sys, glob, os
files = sorted(glob.glob(os.path.join(sys.argv[1], "link-report.*.canon.xml")))
base = open(files[0]).read()
import difflib
for f in files[1:]:
    t = open(f).read()
    if t != base:
        print(f"--- odd run file: {os.path.basename(f)}")
        print("\n".join(list(difflib.unified_diff(base.splitlines(), t.splitlines(), lineterm=""))[:30]))
        break
PYEOF
    bless_fail=1
    continue
  fi

  FLEX_HOME="$FLEX_HOME" WORK_DIR="$w" WORKSPACE="$PWD" NAME="$name" TIER="$tier" \
  KIND="$kind" SRC="$src" CASE_DIR="$case_dir" SRC_FILE="$src_file" FLAGS="$flags" \
  AGREE_RUNS="$AGREE" ATTEMPTS="$ATTEMPTS" python3 - <<'PYEOF'
import hashlib, json, os, re, shutil, zlib

def norm(text, work, flex, ws):
    text = text.replace("\r\n", "\n")
    text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>").replace(ws, "<WORKSPACE>")
    text = re.sub(r'mod="\d+"', 'mod="<MOD>"', text)
    text = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", text)
    # FXG text-wrapper draws (Java unseeded Random suffixes): mask like
    # golden-harness normalize::mask_fxg_text_hashes (css-media common.py).
    text = re.sub(r"(_Text_?)\d{6,}(?=\.as[\"']|[\"'.:\s,)])", "_Text<HASH>", text)
    lines = [ln.rstrip() for ln in text.split("\n")]
    s = "\n".join(lines)
    while s.endswith("\n\n"):
        s = s[:-1]
    if s and not s.endswith("\n"):
        s += "\n"
    return s

def _mask_block(m):
    blk = m.group(0)
    if "<HASH>" in blk:
        blk = re.sub(r'\s(size|optimizedsize)="\d+"', r' \1="<SIZE>"', blk)
    return blk

def canon_link_report(text, work, flex, ws):
    """norm() + sort dep-runs + sort <script> blocks (order is JVM-noise)."""
    s = re.sub(r"<script\b.*?</script>", _mask_block, norm(text, work, flex, ws), flags=re.S)
    out, run = [], []
    def is_dep(line):
        t = line.lstrip()
        return t.startswith("<dep ") and t.rstrip().endswith("/>")
    def flush():
        run.sort()
        out.extend(run)
        run.clear()
    for line in s.split("\n"):
        if is_dep(line):
            run.append(line)
        else:
            flush()
            out.append(line)
    flush()
    s = "\n".join(out)
    spans = [(m.start(), m.end()) for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
    if len(spans) >= 2:
        blocks = sorted(s[a:b] for a, b in spans)
        out_s, prev = "", 0
        for (a, b), blk in zip(spans, blocks):
            out_s += s[prev:a] + blk
            prev = b
        s = out_s + s[prev:]
    return s

name, case_dir = os.environ["NAME"], os.environ["CASE_DIR"]
work = os.environ["WORK_DIR"]
RUNS = [int(x) for x in os.environ["AGREE_RUNS"].split()]
assert len(RUNS) == 5, f"{name}: want 5 agreeing runs, got {RUNS}"
flex, ws = os.environ["FLEX_HOME"], os.environ["WORKSPACE"]

exits = [open(f"{work}/exit.{r}").read().strip() for r in RUNS]
assert len(set(exits)) == 1, f"{name}: exit codes differ across agreeing runs: {exits}"
blessed_exit = int(exits[0])

# stdout/stderr must be byte-identical across agreeing runs after normalization.
stdouts = [norm(open(f"{work}/stdout.{r}", errors="replace").read(), work, flex, ws) for r in RUNS]
stderrs = [norm(open(f"{work}/stderr.{r}", errors="replace").read(), work, flex, ws) for r in RUNS]
assert len(set(stdouts)) == 1, f"{name}: stdout differs across agreeing runs"
assert len(set(stderrs)) == 1, f"{name}: stderr differs across agreeing runs"
open(f"{case_dir}/stdout.txt", "w").write(stdouts[0])
open(f"{case_dir}/stderr.txt", "w").write(stderrs[0])

swf_bytes = swf_uncompressed = masked_sha = None
windows = []
unstable = "swf-order-unstable" in os.environ.get("FLAGS", "")
notes = ""
lrs = []
for r in RUNS:
    p = f"{work}/link-report.{r}.canon.xml"
    try:
        content = open(p).read().strip()
    except FileNotFoundError:
        content = "NONE"
    lrs.append(content if content else "NONE")
assert len(set(lrs)) == 1, f"{name}: canonical link-reports of agreeing group differ (impossible)"
if lrs[0] != "NONE":
    open(f"{case_dir}/link-report.xml", "w").write(lrs[0])

def payload(run):
    d = open(f"{work}/output.{run}.swf", "rb").read()
    assert d[:3] == b"CWS", f"{name}: not a CWS swf"
    return zlib.decompress(d[8:])

def mask_rdf_alt_li_order(z):
    alt_open, alt_close = b"<rdf:Alt>", b"</rdf:Alt>"
    li_open, li_close = b"<rdf:li ", b"</rdf:li>"
    out = z
    search = 0
    while search < len(out):
        a0 = out.find(alt_open, search)
        if a0 < 0:
            break
        start = a0 + len(alt_open)
        a1 = out.find(alt_close, start)
        if a1 < 0:
            break
        block = out[start:a1]
        items = []
        j = 0
        malformed = False
        while j < len(block):
            if not block[j:].startswith(li_open):
                malformed = True
                break
            k = block.find(li_close, j)
            if k < 0:
                malformed = True
                break
            k += len(li_close)
            items.append(block[j:k])
            j = k
        if not malformed and j == len(block) and len(items) > 1:
            out = out[:start] + b"".join(sorted(items)) + out[a1:]
        search = a1 + len(alt_close)
    return out

def mask_date(z):
    # <dc:date> masked and rdf:Alt li order canonicalized (RDF-ALT-ORDER,
    # mirrors Rust swf::mask_swf / tests/fabricated/link-swc/gen/common.py).
    return mask_rdf_alt_li_order(re.sub(rb"<dc:date>.*?</dc:date>", b"<dc:date/>", z, count=1))

try:
    raws = [open(f"{work}/output.{r}.swf", "rb").read() for r in RUNS]
    assert all(raws)
    swf_bytes = len(raws[0])
    if unstable:
        # Bimodal codegen (rare massive SWF flakes, e.g. spark-form):
        # presence + size only; no masked hash, no windows.
        zs = [mask_date(payload(r)) for r in RUNS]
        swf_uncompressed = len(zs[0])
        notes = ("swf-order-unstable: reference SWF bytes are bimodal "
                 "(rare codegen flake); golden on exit/stdout/stderr/link-report + swf size")
        open(f"{case_dir}/output.swf", "wb").write(raws[0])
    else:
        zs = [mask_date(payload(r)) for r in RUNS]
        assert len({len(z) for z in zs}) == 1, f"{name}: uncompressed lengths differ"
        swf_uncompressed = len(zs[0])
    # Union of pairwise diff offsets -> merged windows (stable cases only).
    if not unstable:
        offs = set()
        for i in range(len(RUNS)):
            for j in range(i + 1, len(RUNS)):
                a, b = zs[i], zs[j]
                offs.update(k for k in range(len(a)) if a[k] != b[k])
        if offs:
            for i in sorted(offs):
                if windows and i <= windows[-1][0] + windows[-1][1]:
                    o, l = windows[-1]
                    windows[-1] = (o, i - o + 1)
                else:
                    windows.append((i, 1))
        # Margin: the volatile field is a slow-varying multi-byte timestamp
        # (byte 3+ escapes 5-run detection; a 4th U32 byte likely varies on hour
        # timescales). Expand each window by 1 byte each side, +1 more at the end
        # to cover a full U32 (e.g. (522,2) -> (521,5)). Blinds at most a couple
        # of adjacent structural bytes; documented in integration-matrix.md.
        margined = []
        for o, l in windows:
            o2 = max(0, o - 1)
            margined.append((o2, (o + l + 2) - o2))
        windows = margined
        total = sum(l for _, l in windows)
        assert total <= 24, f"{name}: {total} volatile bytes exceed 24-byte cap: {windows}"
        masked = bytearray(zs[0])
        for o, l in windows:
            masked[o:o + l] = b"\x00" * l
        masked_sha = hashlib.sha256(bytes(masked)).hexdigest()
        open(f"{case_dir}/output.swf", "wb").write(raws[0])
except FileNotFoundError:
    pass  # reference emitted no SWF (nonzero exit)

# Preserve odd-run reports as flake evidence (not compared, ignored by harness).
flake_runs = []
for r in range(1, int(os.environ["ATTEMPTS"]) + 1):
    if r not in RUNS:
        try:
            raw = open(f"{work}/link-report.{r}.xml", errors="replace").read()
        except FileNotFoundError:
            continue
        flake_runs.append(r)
        shutil.copy(f"{work}/link-report.{r}.xml", f"{case_dir}/flake-{r}.xml")

src_bytes = os.path.getsize(os.environ["SRC_FILE"])
src_sha = hashlib.sha256(open(os.environ["SRC_FILE"], "rb").read()).hexdigest()
spec = {
    "name": name,
    "tier": int(os.environ["TIER"]),
    "kind": os.environ["KIND"],
    "src": os.environ["SRC"],
    "src_sha256": src_sha,
    "src_bytes": src_bytes,
    "blessed_exit": blessed_exit,
    "stdout_normalized_sha256": hashlib.sha256(stdouts[0].encode()).hexdigest(),
    "stderr_normalized_sha256": hashlib.sha256(stderrs[0].encode()).hexdigest(),
    "link_report_normalized_sha256": hashlib.sha256(lrs[0].encode()).hexdigest() if lrs[0] != "NONE" else None,
    "swf_bytes": swf_bytes,
    "swf_uncompressed_bytes": swf_uncompressed,
    "swf_stable": not unstable,
    "swf_masked_sha256": masked_sha,
    "swf_volatile_windows": [[o, l] for o, l in windows] or None,
    "bless_attempts": int(os.environ["ATTEMPTS"]),
    "bless_flake_runs": flake_runs,
    "flex_version": "Version 4.16.1 build 20171115",
    "notes": notes,
}
open(f"{case_dir}/spec.json", "w").write(json.dumps(spec, indent=2) + "\n")
print(f"bless {name}: exit={blessed_exit} swf={swf_bytes} windows={windows or []} "
      f"attempts={os.environ['ATTEMPTS']} flakes={flake_runs or []}")
PYEOF
  if [ $? -eq 0 ]; then BLESSED=1; break; fi
  echo "RETRY $name round $round failed (see traceback above); wiping workdir"
  rm -rf "$w" "$case_dir"/stdout.txt "$case_dir"/stderr.txt \
         "$case_dir"/link-report.xml "$case_dir"/output.swf "$case_dir"/spec.json
  done
  if [ "$BLESSED" -eq 0 ]; then bless_fail=1; echo "FAIL  $name (3 rounds failed)"; fi
  rm -f "$plan"
done < tests/corpus.tsv
[ "$fail" -eq 0 ] && [ "$bless_fail" -eq 0 ] || { echo "MISSING/FAILED cases" >&2; exit 1; }
echo OK
