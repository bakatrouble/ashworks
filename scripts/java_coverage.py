#!/usr/bin/env python3
"""Cross-reference the Java reference sources against the Rust port and
classify, per Java method, whether the port carries the behaviour.

Pipeline:

1. Java inventory: every method-sized unit in the SDK compiler/asc trees
   (`apache-flex-sdk-4.16.1-src/modules/{compiler,asc}`), with file, class,
   name, line span, and a capped snippet. Uses tree-sitter when importable
   (`uv run --with tree-sitter --with tree-sitter-java python3
   scripts/java_coverage.py`), else a brace-balanced heuristic fallback.
2. Port inventory: Rust functions under `crates/*/src/` with snippets.
3. Retrieval of candidate counterparts per Java unit:
   - citation graph: `File.java:<line>` citations in Rust comments map to
     the enclosing Java method and the citing Rust function;
   - name twins: Java method name converted to snake_case equals a Rust
     function name (capped per method).
4. `jev choice` classification per pair: faithful / partial / missing,
   with probabilities. Results cache by (java snippet, port snippet) hash
   in `target/jev-coverage-cache.jsonl`; re-runs only pay for new pairs.

Output is a coverage report (per Java file: methods, paired, classified
faithful/partial/missing) plus a gap list. Jev verdicts are review leads,
not proof: retrieval scope and snippet caps affect them, so verify top
gaps against the sources before filing work.

Exit 0 normally; 1 if any jev call still errors after retries; 2 on local
usage errors. `--dry-run` lists pairs without jev calls; `--limit N`
classifies only the first N pairs.

Examples:
  scripts/java_coverage.py --dry-run
  scripts/java_coverage.py --limit 24 --workers 8 --out ~/tmp/coverage.json
  scripts/java_coverage.py --workers 8
"""

import argparse
import concurrent.futures
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_SDK = ROOT / "apache-flex-sdk-4.16.1-src" / "modules"
DEFAULT_CACHE = ROOT / "target" / "jev-coverage-cache.jsonl"
SKIP_DIRS = {"target", "node_modules", ".git", "apache-flex-sdk-4.16.1-src"}
SKIP_FILES = {"crates/golden-harness/src/normalize.rs"}
JAVA_MODULES = ("compiler", "asc")
MODULE_PREFERENCE = ("asc", "compiler")

QUESTION = "Does the Rust port snippet implement the behaviour of the Java code shown?"
OPTIONS = {
    "faithful": "Port implements the Java behaviour faithfully (mechanism equivalent)",
    "partial": "Port implements it partially or by a different mechanism with observable differences",
    "missing": "Port lacks this behaviour (Java behaviour absent in the port snippet)",
    "not_applicable": "Java plumbing/accessor/config boilerplate with no behavioural counterpart needed in the port",
}
PAIR_VERSION = "v4"
MAX_JAVA_CHARS = 1200
MAX_PORT_CHARS = 1200

JAVA_DECL_RE = re.compile(
    r'^\s*(?:(?:public|private|protected|static|final|abstract|synchronized|native|strictfp)\s+)*'
    r'(?:<[^>]+>\s+)?'
    r'(?:[\w\[\]<>,.?]+\s+)?'
    r'([A-Za-z_]\w*)\s*\('
)
JAVA_KEYWORDS = {"if", "for", "while", "switch", "catch", "synchronized", "return", "new", "throw", "assert", "super", "this"}
CITATION_RE = re.compile(r'([A-Z][A-Za-z0-9_]*\.java):(\d+)(?:-(\d+))?')
RUST_FN_RE = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+|async\s+)?fn\s+(\w+)')


def count_java_arity(snippet):
    try:
        inner = snippet[snippet.index("(") + 1:snippet.rindex(")")]
    except ValueError:
        return 0
    inner = inner.strip()
    return inner.count(",") + 1 if inner else 0


def rust_arity(head):
    """Parameter count of a Rust fn signature head (self excluded)."""
    try:
        inner = head[head.index("(") + 1:head.rindex(")")]
    except ValueError:
        return 0
    parts = [p.strip() for p in inner.split(",") if p.strip()]
    return sum(1 for p in parts if p != "self" and not p.startswith("&self") and not p.startswith("&mut self"))


def brace_span(lines, start_idx):
    """Line index where the brace block opening at/after start_idx closes."""
    depth = 0
    opened = False
    in_str = None
    in_block_comment = False
    i = start_idx
    while i < len(lines):
        line = lines[i]
        j = 0
        while j < len(line):
            ch = line[j]
            nxt = line[j + 1] if j + 1 < len(line) else ""
            if in_block_comment:
                if ch == "*" and nxt == "/":
                    in_block_comment = False
                    j += 1
            elif in_str:
                if ch == "\\":
                    j += 1
                elif ch == in_str:
                    in_str = None
            elif ch == "/" and nxt == "*":
                in_block_comment = True
                j += 1
            elif ch == "/" and nxt == "/":
                break
            elif ch in "\"'":
                in_str = ch
            elif ch == "{":
                depth += 1
                opened = True
            elif ch == "}":
                depth -= 1
                if opened and depth == 0:
                    return i
            j += 1
        i += 1
    return len(lines) - 1


def java_inventory_ts(sdk_root):
    """Tree-sitter inventory when `tree_sitter_java` is importable.

    Run with `uv run --with tree-sitter --with tree-sitter-java python3
    scripts/java_coverage.py` or an interpreter that has the packages
    installed; returns None (heuristic fallback) otherwise.
    """
    try:
        import tree_sitter
        import tree_sitter_java
    except ImportError:
        return None
    parser = tree_sitter.Parser(tree_sitter.Language(tree_sitter_java.language()))
    units = []
    by_file = {}
    for module in JAVA_MODULES:
        base = sdk_root / module
        if not base.exists():
            continue
        for path in sorted(base.rglob("*.java")):
            rel = str(path.relative_to(ROOT)) if path.is_relative_to(ROOT) else str(path)
            data = path.read_bytes()
            lines = data.decode("utf-8", errors="ignore").splitlines()
            file_units = []

            def src(node):
                return node.text.decode("utf-8", errors="ignore") if node is not None else ""

            def walk(node, class_stack):
                if node.type in ("class_declaration", "interface_declaration",
                                 "enum_declaration", "record_declaration"):
                    class_stack = class_stack + [src(node.child_by_field_name("name"))]
                if node.type in ("method_declaration", "constructor_declaration"):
                    # Skip abstract/interface declarations (no body block):
                    # their implementations live on implementor classes.
                    if not any(c.type == "block" for c in node.children):
                        return
                    name_node = node.child_by_field_name("name")
                    if name_node is not None:
                        start = node.start_point[0] + 1
                        end = node.end_point[0] + 1
                        params_node = node.child_by_field_name("parameters")
                        def _named(c):
                            v = getattr(c, "is_named")
                            return v() if callable(v) else v
                        arity = (
                            sum(1 for c in params_node.children if _named(c))
                            if params_node is not None else 0
                        )
                        text = "\n".join(lines[start - 1:end])
                        if len(text) > MAX_JAVA_CHARS:
                            text = text[:800] + "\n...[snip]...\n" + text[-400:]
                        unit = {
                            "id": f"{rel}::{'.'.join(class_stack) or path.stem}.{src(name_node)}@{start}",
                            "file": rel,
                            "basename": path.name,
                            "module": module,
                            "class": class_stack[-1] if class_stack else path.stem,
                            "method": src(name_node),
                            "start": start,
                            "end": end,
                            "snippet": text,
                            "arity": arity,
                            "trivial": (end - start) <= 2,
                        }
                        file_units.append(unit)
                        units.append(unit)
                for child in node.children:
                    walk(child, class_stack)

            walk(parser.parse(data).root_node, [])
            by_file[path.name] = by_file.get(path.name, []) + file_units
    return units, by_file


def java_inventory(sdk_root):
    ts = java_inventory_ts(sdk_root)
    if ts is not None:
        print("java inventory: tree-sitter", file=sys.stderr)
        return ts
    print("java inventory: heuristic (tree-sitter unavailable)", file=sys.stderr)
    units = []
    by_file = {}
    for module in JAVA_MODULES:
        base = sdk_root / module
        if not base.exists():
            continue
        for path in sorted(base.rglob("*.java")):
            rel = str(path.relative_to(ROOT)) if path.is_relative_to(ROOT) else str(path)
            lines = path.read_text(encoding="utf-8", errors="ignore").splitlines()
            class_name = path.stem
            file_units = []
            i = 0
            while i < len(lines):
                m = JAVA_DECL_RE.match(lines[i])
                if not m or m.group(1) in JAVA_KEYWORDS:
                    i += 1
                    continue
                # Declaration must reach '(' ... ')' then '{' within a few lines,
                # and must not end with ';' first (abstract/interface decl).
                head = lines[i]
                j = i
                found_open = False
                while j < min(len(lines), i + 40):
                    if "{" in lines[j]:
                        found_open = True
                        break
                    if ";" in lines[j]:
                        break
                    j += 1
                if not found_open:
                    i += 1
                    continue
                # Require a modifier or return type before the name (skip calls):
                if "=" in lines[i][: lines[i].find("(")]:
                    i += 1
                    continue
                prefix = lines[i][: m.start(1)].strip()
                if not prefix and not lines[i].lstrip().startswith(class_name):
                    i += 1
                    continue
                end = brace_span(lines, j)
                text = "\n".join(lines[i : end + 1])
                if len(text) > MAX_JAVA_CHARS:
                    text = text[:800] + "\n...[snip]...\n" + text[-400:]
                snippet = text
                unit = {
                    "id": f"{rel}::{class_name}.{m.group(1)}@{i + 1}",
                    "file": rel,
                    "basename": path.name,
                    "module": module,
                    "class": class_name,
                    "method": m.group(1),
                    "start": i + 1,
                    "end": end + 1,
                    "snippet": snippet,
                    "arity": count_java_arity(snippet),
                    "trivial": (end - i) <= 2,
                }
                file_units.append(unit)
                units.append(unit)
                i = end + 1
            by_file[path.name] = by_file.get(path.name, []) + file_units
    return units, by_file


def to_snake(name):
    step = re.sub(r'(.)([A-Z][a-z]+)', r'\1_\2', name)
    step = re.sub(r'([a-z0-9])([A-Z])', r'\1_\2', step)
    return step.lower()


def rust_inventory():
    fns = []
    by_name = {}
    by_file = {}
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        rel = str(path.relative_to(ROOT))
        if SKIP_DIRS.intersection(path.relative_to(ROOT).parts) or rel in SKIP_FILES:
            continue
        if "src" not in path.relative_to(ROOT).parts:
            continue
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
        for idx, line in enumerate(lines):
            m = RUST_FN_RE.match(line)
            if not m:
                continue
            head = "".join(lines[idx : idx + 6])
            # Skip trait declarations (signature ends ';' before any body)
            # and empty-body stubs (`fn x() {}` / next line `}`) — pairing
            # against them is pure noise.
            brace_at = head.find("{")
            semi_at = head.find(";")
            if semi_at != -1 and (brace_at == -1 or semi_at < brace_at):
                continue
            if "{}" in head or (idx + 1 < len(lines) and lines[idx + 1].strip() == "}"):
                continue
            snippet = "".join(lines[idx : idx + 45])[:MAX_PORT_CHARS]
            fn = {"name": m.group(1), "file": rel, "line": idx + 1, "snippet": snippet,
                  "arity": rust_arity(head)}
            fns.append(fn)
            by_name.setdefault(m.group(1), []).append(fn)
            by_file.setdefault(rel, []).append(fn)
    return fns, by_name, by_file


def enclosing_java_method(file_units, line_no, line_end=None):
    if line_end is not None and line_end > line_no:
        # Citation range: pick the method with maximal span overlap.
        best, best_overlap = None, 0
        for unit in file_units:
            overlap_lines = min(unit["end"], line_end) - max(unit["start"], line_no) + 1
            if overlap_lines > best_overlap:
                best, best_overlap = unit, overlap_lines
        if best is not None:
            return best
    for unit in file_units:
        if unit["start"] <= line_no <= unit["end"]:
            return unit
    # Fall back to the nearest preceding method only within a small gap
    # (brace-span miscounts); far citations are unassigned, not mispaired.
    preceding = [u for u in file_units if u["start"] <= line_no]
    if preceding and line_no - preceding[-1]["end"] <= 80:
        return preceding[-1]
    return None


def enclosing_rust_fn(lines, idx):
    for i in range(idx, max(-1, idx - 120), -1):
        m = RUST_FN_RE.match(lines[i])
        if m:
            return m.group(1)
    return None


STOP_TOKENS = {
    "return", "public", "private", "protected", "static", "final", "void",
    "int", "string", "null", "true", "false", "this", "super", "new",
    "else", "while", "for", "class", "the", "and", "with", "param",
}


def strip_comments(text):
    text = re.sub(r'/\*.*?\*/', ' ', text, flags=re.S)
    return re.sub(r'//[^\n]*', '', text)


def tokens(text):
    words = re.findall(r'[A-Za-z][A-Za-z0-9]*', strip_comments(text))
    out = set()
    for w in words:
        for part in re.findall(r'[a-z]+|[A-Z][a-z]*|\d+', re.sub(r'([a-z0-9])([A-Z])', r'\1_\2', w)):
            token = part.lower()
            if len(token) >= 3 and token not in STOP_TOKENS:
                out.add(token)
    return out


def overlap(java_snippet, rust_snippet):
    a, b = tokens(java_snippet), tokens(rust_snippet)
    if not a or not b:
        return 0
    return len(a & b)


def retrieve(java_units, java_by_basename, rust_by_name, rust_by_file):
    pairs = {}
    ambiguous = 0

    def add_pair(java, rust, via, key=None, rust2=None):
        if key is None:
            key = (java["id"], rust["file"], rust["name"], rust["line"])
        if key not in pairs:
            score = overlap(java["snippet"], rust["snippet"])
            pairs[key] = {"java": java, "rust": rust, "rust2": rust2, "via": via, "overlap": score}

    # Citation graph.
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        rel = str(path.relative_to(ROOT))
        if "src" not in path.relative_to(ROOT).parts or rel in SKIP_FILES:
            continue
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
        for idx, line in enumerate(lines):
            for basename, lineno, lineend in CITATION_RE.findall(line):
                candidates = java_by_basename.get(basename, [])
                if not candidates:
                    continue
                if len({u["file"] for u in candidates}) > 1:
                    ambiguous += 1
                    # Disambiguate duplicate basenames by vocabulary overlap
                    # between the citing window and each candidate file's
                    # best-matching method; module preference breaks ties.
                    window_text = "".join(lines[max(0, idx - 10): idx + 11])
                    files = sorted({u["file"] for u in candidates})
                    def file_score(f):
                        best = max(overlap(u["snippet"], window_text) for u in candidates if u["file"] == f)
                        pref = next((i for i, m in enumerate(MODULE_PREFERENCE) if f"/{m}/" in f), 9)
                        return (-best, pref, f)
                    best_file = min(files, key=file_score)
                    candidates = [u for u in candidates if u["file"] == best_file]
                java = enclosing_java_method(candidates, int(lineno), int(lineend) if lineend else None)
                if java is None or java.get("trivial"):
                    continue
                fn_name = enclosing_rust_fn(lines, idx)
                if fn_name:
                    # Candidates: the window around the citation line, every
                    # fn in the citing file, and sliding windows over the
                    # file — all ranked by identifier overlap with the Java
                    # snippet. Best region wins (doc-comment citations often
                    # sit far from the impl); the runner-up region from a
                    # different fn/window rides along as rust2 so split
                    # implementations are judged on both halves.
                    lo, hi = max(0, idx - 25), idx + 26
                    if lines[idx].lstrip().startswith(("//", "*")):
                        # Citation inside a doc comment: snap forward to the
                        # fn the comment documents.
                        for j in range(idx, min(len(lines), idx + 16)):
                            m2 = RUST_FN_RE.match(lines[j])
                            if m2:
                                fn_name = m2.group(1)
                                lo, hi = j, j + 51
                                break
                    snippet = "".join(lines[lo:hi])[:MAX_PORT_CHARS]
                    cands = [{"name": fn_name, "file": rel, "line": lo + 1, "snippet": snippet}]
                    cands.extend(rust_by_file.get(rel, []))
                    for wstart in range(0, max(1, len(lines) - 50), 12):
                        wname = enclosing_rust_fn(lines, wstart)
                        if wname is None:
                            continue
                        cands.append({
                            "name": wname, "file": rel, "line": wstart + 1,
                            "snippet": "".join(lines[wstart : wstart + 51])[:MAX_PORT_CHARS],
                        })
                    scored = [(overlap(java["snippet"], c["snippet"]), n, c) for n, c in enumerate(cands)]
                    scored.sort(key=lambda t: (-t[0], t[1]))
                    rust = scored[0][2]
                    rust2 = None
                    for score, _, cand in scored[1:]:
                        if score < 2:
                            break
                        if (cand["name"], cand["line"] // 30) != (rust["name"], rust["line"] // 30):
                            rust2 = cand
                            break
                    bucket = (java["id"], rel, rust["name"], rust["line"] // 30)
                    add_pair(java, rust, "citation", key=bucket, rust2=rust2)

    # Name twins: skip constructors (method == class), trivial bodies, and
    # generic names with many Rust definitions; rank by arity closeness,
    # learned crate preference (from citation pairs), then overlap.
    from collections import Counter
    pref = {}
    for pair in pairs.values():
        if pair["via"] != "citation":
            continue
        jdir = pair["java"]["file"].rsplit("/", 1)[0]
        crate = pair["rust"]["file"].split("/")[1] if "/" in pair["rust"]["file"] else ""
        pref.setdefault(jdir, Counter())[crate] += 1
    pref_crate = {d: c.most_common(1)[0][0] for d, c in pref.items() if c}
    for java in java_units:
        if java["method"] == java["class"] or java.get("trivial"):
            continue
        snake = to_snake(java["method"])
        if len(snake) < 6:
            continue
        candidates = rust_by_name.get(snake, [])
        if not candidates or len(candidates) > 4:
            continue
        jdir = java["file"].rsplit("/", 1)[0]
        wanted = pref_crate.get(jdir)
        def rank(r, java=java, wanted=wanted):
            crate = r["file"].split("/")[1] if "/" in r["file"] else ""
            return (abs(java.get("arity", 0) - r.get("arity", 0)),
                    0 if crate == wanted else 1,
                    -overlap(java["snippet"], r["snippet"]))
        ranked = sorted(candidates, key=rank)
        kept = [r for r in ranked if overlap(java["snippet"], r["snippet"]) >= 2][:2]
        if not kept and ranked and overlap(java["snippet"], ranked[0]["snippet"]) >= 1 and len(snake) >= 9:
            kept = ranked[:1]
        for rust in kept:
            add_pair(java, rust, "name")

    # Magnet budget: cap pairs per Rust fn and per Java method (keep the
    # highest-overlap, citation-first pairs) so hub fns don't attract
    # unrelated Java methods via shared vocabulary.
    ordered = sorted(pairs.values(), key=lambda p: (p["via"] != "citation", -p["overlap"]))
    kept_pairs = []
    by_rust, by_java = {}, {}
    for pair in ordered:
        rk = (pair["rust"]["file"], pair["rust"]["line"], pair["rust"]["name"])
        jk = pair["java"]["id"]
        if by_rust.get(rk, 0) >= 3 or by_java.get(jk, 0) >= 3:
            continue
        by_rust[rk] = by_rust.get(rk, 0) + 1
        by_java[jk] = by_java.get(jk, 0) + 1
        kept_pairs.append(pair)
    return kept_pairs, ambiguous


def jev_classify(state):
    """Return (choice, confidence, probabilities, error)."""
    cmd = ["jev", "choice", "-q", QUESTION, "-s", state]
    for key, desc in OPTIONS.items():
        cmd += ["-o", f"{key}={desc}"]
    last = None
    for attempt in range(3):
        try:
            proc = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
        except (OSError, subprocess.TimeoutExpired) as exc:
            return None, None, None, f"jev invocation failed: {exc}"
        if proc.returncode == 0:
            try:
                answer = json.loads(proc.stdout)["answers"]["answer"]
                return answer["choice"], answer.get("confidence"), answer.get("probabilities", {}), None
            except (ValueError, KeyError, TypeError) as exc:
                return None, None, None, f"unparsable jev output: {exc}"
        last = (proc.returncode, proc.stderr.strip()[-300:])
        if proc.returncode == 4 and attempt < 2:
            time.sleep(2 * (attempt + 1))
            continue
        return None, None, None, f"jev exit {proc.returncode}: {proc.stderr.strip()[-300:]}"
    return None, None, None, f"jev retryable failure persisted: {last}"


def pair_state(pair):
    java, rust = pair["java"], pair["rust"]
    state = (
        f"JAVA (reference, {java['file']} {java['class']}.{java['method']}):\n{java['snippet']}\n\n"
        f"PORT (Rust, {rust['file']}:{rust['line']} fn {rust['name']}):\n{rust['snippet']}"
    )
    rust2 = pair.get("rust2")
    if rust2:
        state += (
            f"\n\nPORT (additional region of the same behaviour, "
            f"{rust2['file']}:{rust2['line']} fn {rust2['name']}):\n{rust2['snippet']}"
        )
    return state


def pair_key(pair):
    raw = PAIR_VERSION + "\0" + pair["java"]["snippet"] + "\0" + pair["rust"]["snippet"]
    if pair.get("rust2"):
        raw += "\0" + pair["rust2"]["snippet"]
    return hashlib.sha256(raw.encode()).hexdigest()


def load_cache(cache_path):
    cache = {}
    if cache_path.exists():
        for line in cache_path.read_text(encoding="utf-8").splitlines():
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            cache[row.get("key")] = row
    return cache


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sdk", type=pathlib.Path, default=DEFAULT_SDK)
    parser.add_argument("--dry-run", action="store_true", help="list pairs, make no jev calls")
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--out", type=pathlib.Path, default=None, help="JSON report path")
    parser.add_argument("--min-confidence", type=float, default=0.0, help="only report gaps at/above this confidence")
    args = parser.parse_args(argv)

    print("building Java inventory...", file=sys.stderr)
    java_units, java_by_basename = java_inventory(args.sdk)
    print("building Rust inventory...", file=sys.stderr)
    all_rust_fns, rust_by_name, rust_by_file = rust_inventory()
    pairs, ambiguous = retrieve(java_units, java_by_basename, rust_by_name, rust_by_file)
    pairs.sort(key=lambda p: (p["via"] != "citation", -p["overlap"], p["java"]["file"], p["java"]["start"], p["rust"]["file"]))
    print(f"java methods: {len(java_units)}; pairs: {len(pairs)} "
          f"(citation-ambiguous basenames: {ambiguous})", file=sys.stderr)

    selected = pairs if args.limit is None else pairs[: args.limit]
    if args.dry_run:
        for pair in selected:
            print(f"{pair['java']['file']}::{pair['java']['class']}.{pair['java']['method']} "
                  f"<- {pair['rust']['file']}:{pair['rust']['line']} fn={pair['rust']['name']} via={pair['via']}")
        return 0

    cache = load_cache(args.cache)
    results = []
    todo = []
    for pair in selected:
        key = pair_key(pair)
        hit = cache.get(key)
        if hit is not None:
            results.append({**public_pair(pair), "key": key, "choice": hit.get("choice"),
                            "confidence": hit.get("confidence"), "probabilities": hit.get("probabilities", {}), "cached": True})
        else:
            todo.append((key, pair))

    errors = 0
    new_rows = []
    if todo:
        print(f"classifying {len(todo)} pairs via jev ({args.workers} workers)...", file=sys.stderr)
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
            futures = {pool.submit(jev_classify, pair_state(pair)): (key, pair) for key, pair in todo}
            for future in concurrent.futures.as_completed(futures):
                key, pair = futures[future]
                choice, confidence, probabilities, error = future.result()
                if error is not None:
                    errors += 1
                    print(f"error {pair['java']['id']}: {error}", file=sys.stderr)
                    results.append({**public_pair(pair), "key": key, "choice": "error", "error": error})
                    continue
                row = {**public_pair(pair), "key": key, "choice": choice,
                       "confidence": confidence, "probabilities": probabilities}
                results.append(row)
                new_rows.append(row)
    if new_rows:
        args.cache.parent.mkdir(parents=True, exist_ok=True)
        with args.cache.open("a", encoding="utf-8") as fh:
            for row in new_rows:
                fh.write(json.dumps(row, sort_keys=True) + "\n")

    paired_rust = {(p["rust"]["file"], p["rust"]["line"], p["rust"]["name"]) for p in selected}
    unpaired_rust = [
        {
            "file": f["file"], "line": f["line"], "name": f["name"],
            "trivial": f["snippet"].count("\n") <= 2
            or re.match(r'(get|set|is|has)_', f["name"]) is not None,
        }
        for f in all_rust_fns
        if (f["file"], f["line"], f["name"]) not in paired_rust
    ]
    report = build_report(java_units, results, args.min_confidence, unpaired_rust)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report, indent=1, sort_keys=True), encoding="utf-8")

    counts = {}
    for row in results:
        counts[row["choice"]] = counts.get(row["choice"], 0) + 1
    print(f"classified: {len(results)} ({sum(r.get('cached', False) for r in results)} cached, {errors} errors)")
    for choice in ("faithful", "partial", "missing", "not_applicable", "error"):
        if counts.get(choice):
            print(f"  {choice}: {counts[choice]}")
    print(f"java methods with a retrieved counterpart: {report['paired_methods']}/{report['total_methods']}")
    for gap in report["gaps"][:25]:
        print(f"GAP {gap['choice']} conf={gap['confidence']} {gap['java']} <- {gap['rust']}")
    trivial = sum(1 for u in unpaired_rust if u["trivial"])
    print(f"unpaired rust fns (no Java counterpart retrieved): {len(unpaired_rust)} "
          f"({trivial} trivial accessors/short fns, {len(unpaired_rust) - trivial} substantive)")
    return 1 if errors else 0


def public_pair(pair):
    java, rust = pair["java"], pair["rust"]
    return {
        "java": f"{java['file']}::{java['class']}.{java['method']}@{java['start']}",
        "java_file": java["file"],
        "rust": f"{rust['file']}:{rust['line']} fn={rust['name']}",
        "via": pair["via"],
        "overlap": pair.get("overlap", 0),
        "rust2": (f"{pair['rust2']['file']}:{pair['rust2']['line']} fn={pair['rust2']['name']}"
                  if pair.get("rust2") else None),
    }


def build_report(java_units, results, min_confidence, unpaired_rust=()):
    paired_ids = {r["java"] for r in results}
    by_file = {}
    for unit in java_units:
        entry = by_file.setdefault(unit["file"], {"total": 0, "paired": 0, "faithful": 0, "partial": 0, "missing": 0, "not_applicable": 0})
        entry["total"] += 1
    for unit in java_units:
        pass
    files_of = {f"{u['file']}::{u['class']}.{u['method']}@{u['start']}": u["file"] for u in java_units}
    for row in results:
        entry = by_file.get(row["java_file"])
        if entry is None:
            continue
        if row["choice"] in ("faithful", "partial", "missing", "not_applicable"):
            entry[row["choice"]] = entry.get(row["choice"], 0) + 1
    for java_id, file in files_of.items():
        if java_id in paired_ids:
            by_file[file]["paired"] += 1
    gaps = [
        {"java": r["java"], "rust": r["rust"], "choice": r["choice"], "confidence": r.get("confidence")}
        for r in results
        if r["choice"] in ("partial", "missing") and (r.get("confidence") or 0) >= min_confidence
    ]
    gaps.sort(key=lambda g: (g["choice"] != "missing", -(g["confidence"] or 0)))
    return {
        "total_methods": len(java_units),
        "paired_methods": sum(1 for u in java_units if f"{u['file']}::{u['class']}.{u['method']}@{u['start']}" in paired_ids),
        "by_file": by_file,
        "gaps": gaps,
        "results": results,
        "unpaired_rust": list(unpaired_rust),
    }


if __name__ == "__main__":
    sys.exit(main())
