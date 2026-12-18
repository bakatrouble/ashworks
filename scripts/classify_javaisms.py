#!/usr/bin/env python3
"""Flag surface Java-isms that could be rewritten as idiomatic Rust (FLEX-263).

Analysis tooling only: this script never rewrites code. It enumerates
production functions (plus the module-level `static`/`thread_local!` and
pair-table type definitions a function-only scan would miss) under
`crates/*/src` and `bin/*/src`, prefilters deterministically on cheap
signals, and asks `jev choice` per candidate whether the snippet carries a
surface Java-ism with a clearly more idiomatic, behaviour-preserving Rust
formulation. The answer is one category key (a-l, or `none`) plus the
caller's confidence; the one-line rewrite hint is the deterministic gloss
for that category (`REWRITE_HINTS`), not model free text.

Modelled on scripts/classify_byte_parity.py and reusing its helpers by
import (`source_functions`, `load_cache`, `ROOT`) plus `jev_call`/
`brace_span` from scripts/test_quality.py, so enumeration, caching
(body-hash + question-version keyed, in target/) and exit-code-4 retry
behaviour stay in one place. Differences are the taxonomy, the signals,
module-level items, and an evenly spaced `--sample` for pilots.

Categories (FLEX-263):
  panic_stringly_error   panic!/expect for recoverable input errors,
                         Result<_, String> stringly errors
  java_accessor_naming   get_/set_/is_ Java-bean naming/pairs in pub APIs
  downcast_ladder        Box<dyn Trait> + as_any/downcast ladder
  sentinel_return        -1 sentinel returns instead of Option/Result
  index_loop             index loops where iterators fit
  deep_clone_tree        clone_box/clone storms where Rc/borrow fits
  vec_pair_map           Vec<(K, V)> pairs standing in for a map
  flag_or_long_params    bool-flag / long positional params (Java overloads)
  global_static_state    static/thread_local mutable mirroring Java statics
  string_builder_concat  StringBuilder-style building vs write!/format!
  manual_eq_hash_cmp     manual equals/hashCode/compareTo vs derive
  null_pyramid           nested Option checks vs let-else/combinators

Exclusions, enforced by the question wording and the prefilter: the
FFDec file-by-file port STRUCTURE itself is a stated decision (only
surface idioms are flagged), parity-maintenance machinery already
classified by classify_byte_parity.py is out of scope, generated files
(`generated/` parts or `*.generated.rs`, mirroring scripts/check-layout.py)
and tests are not scanned.

Prefilter: a candidate needs one strong signal or at least two weak ones
(see `assess`; v2 thresholds follow the v1 pilot hand-check documented in
docs/workflow/javaisms-audit.md). If candidates exceed
--max-candidates (default 3000) the
strongest by signal score are kept and the skipped count is reported;
nothing is silently dropped. Enumeration reuses classify_byte_parity's
`source_functions`, so its known limits apply (the shared FN_RE does not
match `async fn`/`unsafe fn` signatures).

Jev verdicts are review leads, not proof.

Usage:
  scripts/classify_javaisms.py --dry-run
  scripts/classify_javaisms.py --sample 60 --workers 6 --out ~/tmp/javaisms/pilot60.jsonl
  scripts/classify_javaisms.py --workers 6 --out ~/tmp/javaisms/javaisms.jsonl --summary ~/tmp/javaisms/summary.md
(run with system python3; `jev` must be on PATH and `jev auth status` ok)
"""

import argparse
import collections
import concurrent.futures
import hashlib
import json
import pathlib
import re
import sys
import threading

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from classify_byte_parity import ROOT, load_cache, source_functions  # noqa: E402
from test_quality import brace_span, jev_call  # noqa: E402

DEFAULT_CACHE = ROOT / "target" / "jev-javaisms-cache.jsonl"
QUESTION_VERSION = "javaisms-v2"
CACHE_KIND = "javaisms-choice"
MAX_SNIPPET = 3500
DEFAULT_MAX_CANDIDATES = 3000

QUESTION = (
    "Does this Rust production function (or type/static definition) carry a "
    "SURFACE Java-ism that has a clearly more idiomatic Rust formulation "
    "WITHOUT changing behaviour? Choose the single dominant category only "
    "when a reviewer could apply it confidently from this snippet alone; "
    "otherwise choose none. panic_stringly_error: panic!/expect on "
    "recoverable input errors, or Result<_, String> stringly errors (NOT a "
    "panic for a programmer invariant established by a preceding check, and "
    "NOT a deliberate Java-exception channel in a trait with no error "
    "return). java_accessor_naming: get_/set_/is_ Java-bean naming or "
    "getter/setter pairs in a public API where plain Rust naming or fields "
    "would do (NOT ordinary idiomatic predicates like is_empty, NOT one "
    "conventional getter). downcast_ladder: Box<dyn Trait> plus "
    "as_any/downcast_ref chains, or instanceof-style type ladders an enum "
    "or a trait method would replace. sentinel_return: -1-style sentinel "
    "returns standing in for Option/Result. index_loop: index-based loops "
    "or manual counter state where iterators/combinators clearly fit. "
    "deep_clone_tree: repeated deep cloning (clone_box/clone storms) of "
    "trees where Rc or borrowing would do. vec_pair_map: Vec<(K, V)> "
    "ordered pairs used as a map where IndexMap/HashMap fits. "
    "flag_or_long_params: many positional or boolean-flag parameters "
    "mirroring Java overloads where a builder/options struct/enum fits. "
    "global_static_state: static/thread_local mutable registries mirroring "
    "Java statics. string_builder_concat: StringBuilder-style "
    "concatenation/push_str accumulation where write!/format! clearly "
    "fits better. manual_eq_hash_cmp: manual equals/hashCode/compareTo "
    "logic where derive(PartialEq/Eq/Hash/Ord) fits. null_pyramid: nested "
    "Option/null checks where let-else, combinators or ? clearly flatten. "
    "Choose none when the shape deliberately mirrors a Java/FFDec port "
    "STRUCTURE (file/class layout mirroring is a stated decision, not a "
    "surface idiom), when it is parity-maintenance machinery (Java "
    "ordering/hashing/encoding), when the idiom is ordinary correct Rust, "
    "or when you cannot name a behaviour-preserving rewrite. Do not flag "
    "port structure itself. "
    "SURFACE PASS ONLY (tuned after the v1 pilot, strict precision 13/32): "
    "flag rewrites local to this function, or a small trait-method addition. "
    "If the only fix is replacing a whole trait/Box<dyn> hierarchy with an "
    "enum, that belongs to the structural pass: choose none here for a lone "
    "downcast_ref type-test or single optional downcast extraction (the "
    "sanctioned Any pattern), and for the per-impl downcast a trait's own "
    "equality/kind dispatch (item_equals/value_equals) makes against its own "
    "type -- unless this function itself tests >=3 distinct types or repeats "
    "the same downcast-plus-action shape. index_loop only for a simple "
    "counted/filter loop over a collection: hand-written scanners, parsers "
    "and walkers with mutable index/depth/string state or irregular jumps, "
    "and loops already written with iterators/enumerate, are none (cloning "
    "borrowed inputs into owned outputs is not by itself deep_clone_tree; "
    "a lone clone_box() return is none). Recursive forwarding or computed "
    "trait methods (get_through_*, return_type-style) are not Java bean "
    "accessors. flag_or_long_params: a pure forwarding wrapper passing an "
    "unchanged parameter list to one callee is none, unless the parameters "
    "form an obvious named group (bounds/context) or a bool selects the "
    "mode/branch."
)

OPTIONS = {
    "panic_stringly_error": "panic!/expect on recoverable errors, or Result<_, String> stringly errors",
    "java_accessor_naming": "get_/set_/is_ Java-bean naming or accessor pairs in a pub API",
    "downcast_ladder": "Box<dyn Trait> + as_any/downcast chains or instanceof ladder an enum/trait method would replace",
    "sentinel_return": "-1/null sentinel return instead of Option/Result",
    "index_loop": "Index-based loop/manual counter where iterators clearly fit",
    "deep_clone_tree": "Deep clone/clone_box storm where Rc/borrowing fits",
    "vec_pair_map": "Vec<(K, V)> pairs used as a map instead of IndexMap/HashMap",
    "flag_or_long_params": "Bool flags or long positional params mirroring Java overloads",
    "global_static_state": "static/thread_local mutable state mirroring Java statics",
    "string_builder_concat": "StringBuilder-style concatenation where write!/format! fits better",
    "manual_eq_hash_cmp": "Manual equals/hashCode/compareTo where derive fits",
    "null_pyramid": "Nested Option/null checks vs let-else/combinators/?",
    "none": "No clear behaviour-preserving idiomatic rewrite, deliberate faithful port structure, parity machinery, or ordinary Rust",
}

REWRITE_HINTS = {
    "panic_stringly_error": "return a typed Result/error instead of panic!/expect or Result<_, String>",
    "java_accessor_naming": "drop the Java bean name: plain field/accessor name in Rust style",
    "downcast_ladder": "replace the downcast ladder with an enum or a trait method",
    "sentinel_return": "return Option/Result instead of a -1 sentinel",
    "index_loop": "rewrite the index loop with iterators/combinators",
    "deep_clone_tree": "share with Rc/borrow instead of deep-cloning the tree",
    "vec_pair_map": "use IndexMap/HashMap instead of Vec<(K, V)> pairs",
    "flag_or_long_params": "group params into an options struct/builder/enum",
    "global_static_state": "own the state on a value instead of a static/thread_local registry",
    "string_builder_concat": "build with write!/format! instead of StringBuilder-style concatenation",
    "manual_eq_hash_cmp": "delete manual equals/hashCode/compareTo in favour of derive",
    "null_pyramid": "flatten nested Option checks with let-else/combinators/?",
    "none": None,
}

JAVA_EQ_NAMES = {"equals", "hash_code", "hashcode", "compare_to", "compareTo"}
CONTROL_RE = re.compile(r"\b(?:if|for|while|loop|match)\b")
INDEX_LOOP_RES = (
    re.compile(r"\bfor\s+(?:\w+|_)\s+in\s+0\s*\.\."),
    re.compile(r"\bwhile\s+\w+\s*<\s*[\w.]+\.len\(\)"),
)
SENTINEL_RES = (
    re.compile(r"\breturn\s+-\s*1\b"),
    re.compile(r"=>\s*-\s*1\b"),
    re.compile(r"=\s*-\s*1\s*[;,]"),
)


def crate_of(rel):
    parts = pathlib.PurePosixPath(rel).parts
    if parts and parts[0] == "crates" and len(parts) > 1:
        return parts[1]
    if parts and parts[0] == "bin" and len(parts) > 1:
        return "bin/" + parts[1]
    return parts[0] if parts else "?"


def is_generated(rel_path):
    p = pathlib.Path(rel_path)
    return "generated" in p.parts or p.name.endswith(".generated.rs")


def split_signature(body):
    idx = body.find("{")
    if idx < 0:
        return body, ""
    return body[:idx], body[idx:]


def _split_top_level(text):
    parts, depth_paren, depth_bracket, depth_angle, cur = [], 0, 0, 0, ""
    for ch in text:
        if ch == "(":
            depth_paren += 1
        elif ch == ")":
            depth_paren = max(0, depth_paren - 1)
        elif ch == "[":
            depth_bracket += 1
        elif ch == "]":
            depth_bracket = max(0, depth_bracket - 1)
        elif ch == "<":
            depth_angle += 1
        elif ch == ">" and depth_angle:
            depth_angle -= 1
        if ch == "," and not (depth_paren or depth_bracket or depth_angle):
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        parts.append(cur)
    return [p.strip() for p in parts if p.strip()]


def count_params(signature):
    start = signature.find("(")
    if start < 0:
        return 0, 0
    depth, end = 0, -1
    for i in range(start, len(signature)):
        if signature[i] == "(":
            depth += 1
        elif signature[i] == ")":
            depth -= 1
            if depth == 0:
                end = i
                break
    if end < 0:
        return 0, 0
    params = _split_top_level(signature[start + 1:end])
    params = [
        p for p in params
        if not re.match(r"^(?:&\s*)?(?:mut\s+)?self\b", p)
        and not re.match(r"^self\s*:", p)
    ]
    bools = sum(1 for p in params if re.search(r":\s*&?\s*(?:mut\s+)?bool\b", p))
    return len(params), bools


def _doc_prefix(snippet, body):
    if snippet.endswith(body):
        return snippet[: len(snippet) - len(body)]
    return ""


def signals(name, body, snippet, pair_stems=()):
    signature, after = split_signature(body)
    param_count, bool_param_count = count_params(signature)
    clone_count = body.count(".clone()")
    in_loop = bool(re.search(r"\b(?:for|while|loop)\b|\.iter(?:_mut)?\s*\(", after))
    control_free = not CONTROL_RE.search(after)
    trivial = (
        body.count("\n") + 1 <= 6
        and control_free
        and "self." in after
    )
    doc = _doc_prefix(snippet, body)
    manual_idx = re.search(r"\bwhile\s+(\w+)\s*<", after)
    index_loop = any(p.search(after) for p in INDEX_LOOP_RES) or bool(
        manual_idx
        and re.search(rf"\b{re.escape(manual_idx.group(1))}\s*(?:\+=|=\s*{re.escape(manual_idx.group(1))}\s*\+)", after)
    )
    advances = len(re.findall(r"\b\w+\s*(?:\+=|-=)", after))
    return {
        "downcast": len(re.findall(r"downcast_(?:ref|mut)\b", body)),
        "index_scanner_like": int(index_loop and advances >= 4),
        "panic_expect": len(re.findall(r"\bpanic!\s*\(|\.(?:expect|unwrap)\s*\(", body)),
        "stringly_result": int(bool(
            re.search(r"Result\s*<.*,\s*(?:String|&str|&'static\s+str)\s*>", signature, re.S)
        )),
        "sentinel_minus1": sum(len(p.findall(body)) for p in SENTINEL_RES),
        "vec_pair": len(re.findall(r"Vec<\s*\(", body)),
        "vec_pair_signature": len(re.findall(r"Vec<\s*\(", signature)),
        "clone_box": body.count("clone_box"),
        "clone_in_loop": clone_count if in_loop else 0,
        "param_count": param_count,
        "bool_param_count": bool_param_count,
        "trivial_getset": int(bool(
            re.match(r"(?:get|set)_\w+", name) and trivial
        )),
        "getset_pair": int(bool(
            name.startswith(("get_", "set_"))
            and name[4:] in pair_stems
            and trivial
        )),
        "trivial_is": int(bool(re.match(r"is_\w+", name) and trivial)),
        "index_loop": int(index_loop),
        "global_static": int(bool(
            re.search(r"thread_local!|\bstatic\s+(?:mut\s+)?[A-Z][A-Z0-9_]*\s*:", body)
        )),
        "manual_java_eq_name": int(name in JAVA_EQ_NAMES),
        "push_str": body.count("push_str"),
        "option_let_some": len(re.findall(r"if\s+let\s+Some\b", body)),
        "java_doc_mention": int(bool(re.search(r"\bJava\b", doc))),
    }


def assess(sig):
    """One strong signal or at least two weak ones makes a candidate."""
    strong, weak = [], []
    if sig["downcast"] >= 3:
        strong.append("downcast")
    elif sig["downcast"] == 2:
        weak.append("downcast")
    if sig["panic_expect"] >= 1:
        strong.append("panic_expect")
    if sig["stringly_result"]:
        strong.append("stringly_result")
    if sig["sentinel_minus1"] >= 1:
        strong.append("sentinel_minus1")
    if sig.get("vec_pair_signature", 0) >= 1 or sig["vec_pair"] >= 2:
        strong.append("vec_pair")
    elif sig["vec_pair"] == 1:
        weak.append("vec_pair")
    if sig["clone_box"] >= 2:
        strong.append("clone_box")
    elif sig["clone_box"] == 1:
        weak.append("clone_box")
    if sig["clone_in_loop"] >= 3:
        strong.append("clone_in_loop")
    elif sig["clone_in_loop"] >= 2:
        weak.append("clone_in_loop")
    if sig["param_count"] >= 6:
        strong.append("param_count")
    elif sig["param_count"] == 5:
        weak.append("param_count")
    if sig["bool_param_count"] >= 3:
        strong.append("bool_param_count")
    elif sig["bool_param_count"] == 2:
        weak.append("bool_param_count")
    if sig["getset_pair"]:
        strong.append("getset_pair")
    elif sig["trivial_getset"]:
        weak.append("trivial_getset")
    if sig["trivial_is"]:
        weak.append("trivial_is")
    if sig["index_loop"] and not sig.get("index_scanner_like"):
        strong.append("index_loop")
    elif sig["index_loop"]:
        weak.append("index_loop")
    if sig["global_static"]:
        strong.append("global_static")
    if sig["manual_java_eq_name"]:
        strong.append("manual_java_eq_name")
    if sig["push_str"] >= 3:
        weak.append("push_str")
    if sig["option_let_some"] >= 2:
        weak.append("option_let_some")
    # java_doc_mention is recorded as context but no longer triggers alone:
    # FFDec doc citations are everywhere and v1 weak-only candidates were
    # mostly java_doc + trivial-accessor pairs.
    return strong, weak, bool(strong or len(weak) >= 2), 3 * len(strong) + len(weak)


def _context_above(lines, i):
    context, j = [], i - 1
    while j >= 0 and lines[j].lstrip().startswith(("///", "//!", "#[")):
        context.append(lines[j])
        j -= 1
    context.reverse()
    return context


def module_items(lines, rel_file, fn_spans):
    """Top-level thread_local!/static/type units a fn scan misses."""
    def in_fn(lineno):
        return any(a <= lineno <= b for a, b in fn_spans)

    out, i = [], 0
    while i < len(lines):
        lineno = i + 1
        line = lines[i]
        if in_fn(lineno) or line.lstrip().startswith("//"):
            i += 1
            continue
        m_thread = re.search(r"\bthread_local!\s*\{", line)
        m_static = re.match(
            r"\s*(?:pub(?:\([^)]*\))?\s+)?static\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)", line)
        m_type = re.search(r"\b(?:struct|enum)\s+(\w+)", line)
        if m_thread:
            end = brace_span(lines, i)
            block = "".join(lines[i:end + 1])
            m_name = re.search(r"\bstatic\s+(?:mut\s+)?(\w+)", block)
            snippet = ("".join(_context_above(lines, i)) + block)[:MAX_SNIPPET]
            out.append({"file": rel_file, "line": lineno,
                        "name": m_name.group(1) if m_name else "thread_local",
                        "kind": "thread_local", "lines": end - i + 1,
                        "body": block, "snippet": snippet})
            i = end + 1
            continue
        if m_static and (
                re.search(r"[:=;]\s*$", line.strip())
                or line.rstrip().endswith((";", "="))):
            snippet = ("".join(_context_above(lines, i)) + line)[:MAX_SNIPPET]
            out.append({"file": rel_file, "line": lineno, "name": m_static.group(1),
                        "kind": "static", "lines": 1, "body": line, "snippet": snippet})
            i += 1
            continue
        if m_type:
            end = brace_span(lines, i)
            block = "".join(lines[i:end + 1])
            if re.search(r"Vec<\s*\(", block):
                snippet = ("".join(_context_above(lines, i)) + block)[:MAX_SNIPPET]
                out.append({"file": rel_file, "line": lineno, "name": m_type.group(1),
                            "kind": "type", "lines": end - i + 1,
                            "body": block, "snippet": snippet})
            i = end + 1 if end > i else i + 1
            continue
        i += 1
    return out


def collect_candidates(crate_filter=()):
    files = sorted(
        list((ROOT / "crates").glob("*/src/**/*.rs"))
        + list((ROOT / "bin").glob("*/src/**/*.rs"))
    )
    candidates, scanned = [], {"files": 0, "functions": 0, "module_items": 0}
    for path in files:
        rel = str(path.relative_to(ROOT))
        if is_generated(rel):
            continue
        crate = crate_of(rel)
        if crate_filter and crate not in crate_filter:
            continue
        scanned["files"] += 1
        fns = source_functions(path)
        scanned["functions"] += len(fns)
        gets = {f["name"][4:] for f in fns if f["name"].startswith("get_")}
        sets = {f["name"][4:] for f in fns if f["name"].startswith("set_")}
        pair_stems = gets & sets
        fn_spans = [(f["line"], f["line"] + f["lines"] - 1) for f in fns]
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
        items = module_items(lines, rel, fn_spans)
        scanned["module_items"] += len(items)
        units = [
            {"file": f["file"], "line": f["line"], "name": f["name"], "kind": "fn",
             "lines": f["lines"], "body": f["body"], "snippet": f["snippet"]}
            for f in fns
        ] + items
        for unit in units:
            sig = signals(unit["name"], unit["body"], unit["snippet"], pair_stems)
            strong, weak, candidate, score = assess(sig)
            if not candidate:
                continue
            unit = dict(unit)
            unit.update({
                "crate": crate,
                "hash": hashlib.sha256(unit["body"].encode()).hexdigest(),
                "signals": sig,
                "reasons": strong + weak,
                "strong_signals": strong,
                "candidate_score": score,
            })
            candidates.append(unit)
    candidates.sort(key=lambda u: (u["file"], u["line"], u["name"]))
    return candidates, scanned


def cap_candidates(candidates, max_candidates):
    if len(candidates) <= max_candidates:
        return candidates, 0
    ranked = sorted(
        candidates,
        key=lambda u: (-u["candidate_score"], u["file"], u["line"], u["name"]),
    )
    kept = ranked[:max_candidates]
    skipped = len(candidates) - len(kept)
    kept.sort(key=lambda u: (u["file"], u["line"], u["name"]))
    return kept, skipped


def sample_evenly(rows, sample):
    if sample is None or sample >= len(rows):
        return rows
    if sample <= 1:
        return rows[:sample]
    picked, seen = [], set()
    for i in range(sample):
        idx = round(i * (len(rows) - 1) / (sample - 1))
        if idx not in seen:
            seen.add(idx)
            picked.append(rows[idx])
    return picked


def jev_ask(unit):
    state = f"RUST {unit['kind'].upper()} {unit['file']} {unit['name']}:\n{unit['snippet']}"
    cmd = ["jev", "choice", "-q", QUESTION, "-s", state]
    for key, desc in OPTIONS.items():
        cmd += ["-o", f"{key}={desc}"]
    out, err = jev_call(cmd)
    if err:
        return None, None, err
    try:
        answer = json.loads(out)["answers"]["answer"]
        return answer["choice"], answer.get("confidence"), None
    except (ValueError, KeyError, TypeError) as exc:
        return None, None, f"unparsable jev output: {exc}"


_CACHE_LOCK = threading.Lock()


def classify(unit, cache, cache_path):
    key = (CACHE_KIND, unit["hash"], QUESTION_VERSION)
    hit = cache.get(key)
    cached = hit is not None
    if cached:
        category, confidence, error = hit.get("verdict"), hit.get("confidence"), hit.get("error")
    else:
        category, confidence, error = jev_ask(unit)
        if not error:
            with _CACHE_LOCK:
                with cache_path.open("a", encoding="utf-8") as handle:
                    handle.write(json.dumps({
                        "kind": CACHE_KIND, "hash": unit["hash"], "qver": QUESTION_VERSION,
                        "verdict": category, "confidence": confidence,
                    }, sort_keys=True) + "\n")
    return {
        "file": unit["file"], "line": unit["line"], "name": unit["name"],
        "fn": unit["name"], "kind": unit["kind"], "crate": unit["crate"],
        "lines": unit["lines"], "hash": unit["hash"],
        "category": category, "confidence": confidence,
        "rewrite_hint": REWRITE_HINTS.get(category) if category else None,
        "signals": unit["signals"], "reasons": unit["reasons"],
        "strong_signals": unit["strong_signals"],
        "candidate_score": unit["candidate_score"],
        "cached": cached, "error": error,
    }


def _signal_summary(row):
    return ",".join(
        name for name in row["reasons"]
    ) or "-"


def write_summary(results, meta, path):
    flagged = [
        r for r in results
        if r["category"] and r["category"] != "none" and not r["error"]
    ]
    per_crate = collections.Counter(r["crate"] for r in results)
    flagged_crate = collections.Counter(r["crate"] for r in flagged)
    per_category = collections.Counter(r["category"] for r in flagged)
    cat_crate = collections.Counter((r["crate"], r["category"]) for r in flagged)
    errors = [r for r in results if r["error"]]
    top = sorted(
        flagged,
        key=lambda r: (-(r["confidence"] or 0), -r["candidate_score"], r["file"], r["line"]),
    )[:40]
    lines = [
        "# Java-isms audit — summary (jev leads, not proof)",
        "",
        f"- Question version: `{QUESTION_VERSION}` (cache kind `{CACHE_KIND}`)",
        f"- Candidates classified: {len(results)}"
        + (f" ({meta['selection']})" if meta.get("selection") else ""),
        f"- Prefilter candidates before cap: {meta['prefilter']}; "
        f"skipped over cap: {meta['skipped']}",
        f"- Flagged (category != none, no error): {len(flagged)}; errors: {len(errors)}",
        f"- Workers: {meta.get('workers')}; dry-run scanned: {meta.get('scanned')}",
        "",
        "## Counts per crate",
        "",
        "| crate | candidates | flagged |",
        "|---|---:|---:|",
    ]
    for crate in sorted(per_crate):
        lines.append(f"| {crate} | {per_crate[crate]} | {flagged_crate.get(crate, 0)} |")
    lines += ["", "## Counts per category", "",
              "| category | flagged | rewrite hint |", "|---|---:|---|"]
    for cat in sorted(per_category, key=lambda c: -per_category[c]):
        lines.append(f"| {cat} | {per_category[cat]} | {REWRITE_HINTS.get(cat) or '-'} |")
    lines += ["", "## Counts per category per crate (flagged only)", "",
              "| crate | category | flagged |", "|---|---|---:|"]
    for (crate, cat), n in sorted(cat_crate.items(), key=lambda kv: (-kv[1], kv[0])):
        lines.append(f"| {crate} | {cat} | {n} |")
    lines += ["", "## Top 40 leads", "",
              "| # | confidence | category | location | fn | signals | hint |",
              "|---:|---:|---|---|---|---|---|"]
    for i, r in enumerate(top, 1):
        loc = f"{r['file']}:{r['line']}"
        lines.append(
            f"| {i} | {r['confidence']} | {r['category']} | {loc} | {r['name']} "
            f"| {_signal_summary(r)} | {r['rewrite_hint'] or '-'} |"
        )
    if meta.get("skipped"):
        lines += ["", f"Skipped over the {meta['max_candidates']}-candidate cap: "
                  f"{meta['skipped']} lower-scored prefilter candidates "
                  "(see docs/workflow/javaisms-audit.md)."]
    if errors:
        lines += ["", "## Errors", ""]
        for r in errors[:20]:
            lines.append(f"- {r['file']}:{r['line']} {r['name']}: {r['error']}")
    lines += ["", "Jev verdicts are review leads, not proof: confirm each lead "
              "against the code (and the FFDec port-structure exclusions) "
              "before changing behaviour."]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dry-run", action="store_true", help="prefilter signals only, no jev calls")
    parser.add_argument("--workers", type=int, default=6)
    parser.add_argument("--limit", type=int, default=None, help="first N candidates (file order)")
    parser.add_argument("--sample", type=int, default=None,
                        help="N candidates evenly spaced over the file-sorted list (pilots)")
    parser.add_argument("--crate", action="append", default=[],
                        help="restrict to a crate (repeatable; bin as bin/<name>)")
    parser.add_argument("--max-candidates", type=int, default=DEFAULT_MAX_CANDIDATES)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--out", type=pathlib.Path, help="write JSONL results here")
    parser.add_argument("--summary", type=pathlib.Path, help="write ranked markdown summary here")
    args = parser.parse_args(argv)
    if args.limit is not None and args.sample is not None:
        parser.error("give at most one of --limit/--sample")

    candidates, scanned = collect_candidates(args.crate)
    prefilter = len(candidates)
    candidates, skipped = cap_candidates(candidates, args.max_candidates)
    selection = None
    if args.limit is not None:
        candidates = candidates[:args.limit]
        selection = f"limit {args.limit}"
    elif args.sample is not None:
        candidates = sample_evenly(candidates, args.sample)
        selection = f"sample {args.sample} evenly spaced"

    if args.dry_run:
        per_crate = collections.Counter(u["crate"] for u in candidates)
        signal_hits = collections.Counter()
        for u in candidates:
            for name in u["reasons"]:
                signal_hits[name] += 1
        summary = {
            "question_version": QUESTION_VERSION,
            "scanned": scanned,
            "prefilter_candidates": prefilter,
            "candidates": len(candidates),
            "skipped_over_cap": skipped,
            "max_candidates": args.max_candidates,
            "selection": selection,
            "per_crate": dict(sorted(per_crate.items())),
            "signal_hits": dict(sorted(signal_hits.items())),
        }
        if args.out:
            args.out.parent.mkdir(parents=True, exist_ok=True)
            with args.out.open("w", encoding="utf-8") as handle:
                for u in candidates:
                    handle.write(json.dumps({
                        "file": u["file"], "line": u["line"], "name": u["name"],
                        "fn": u["name"], "kind": u["kind"], "crate": u["crate"],
                        "lines": u["lines"], "hash": u["hash"], "signals": u["signals"],
                        "reasons": u["reasons"], "strong_signals": u["strong_signals"],
                        "candidate_score": u["candidate_score"],
                    }, sort_keys=True) + "\n")
        print(json.dumps(summary, sort_keys=True))
        return 0

    cache_path = args.cache
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    cache = load_cache(cache_path)
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
        results = list(pool.map(lambda u: classify(u, cache, cache_path), candidates))

    counts = collections.Counter(r["error"] or r["category"] or "unknown" for r in results)
    errors = sum(1 for r in results if r["error"])
    flagged = sum(
        1 for r in results
        if r["category"] and r["category"] != "none" and not r["error"]
    )
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("w", encoding="utf-8") as handle:
            for r in results:
                handle.write(json.dumps(r, sort_keys=True) + "\n")
    if args.summary:
        write_summary(results, {
            "prefilter": prefilter, "skipped": skipped,
            "max_candidates": args.max_candidates, "selection": selection,
            "workers": args.workers, "scanned": scanned,
        }, args.summary)
    print(json.dumps({
        "total": len(results), "verdicts": dict(sorted(counts.items())),
        "errors": errors, "flagged": flagged,
        "prefilter_candidates": prefilter, "skipped_over_cap": skipped,
        "selection": selection,
    }, sort_keys=True))
    return 0 if not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
