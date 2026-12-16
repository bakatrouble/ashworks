#!/usr/bin/env python3
"""Classify potential carve-outs across the codebase with the `jev` CLI.

A *carve-out* is behaviour branched or keyed to a specific test-case id,
fixture/file name, input path, exact byte size/count, or expected output
string, instead of a general rule (here: a rule ported from the reference
implementation).

Two stages:

1. Deterministic pre-filter. Rust sources under `crates/*/src/` are scanned
   for line patterns that nominate carve-out candidates:
   - kebab-case string literals that look like case ids,
   - `contains`/`starts_with`/`ends_with` on string literals,
   - equality against string literals,
   - comparisons against multi-digit numeric literals (magic sizes),
   - string literals naming `.mxml`/`.swc`/`.as` inputs.
   Each hit becomes a snippet (enclosing-function signature + a window of
   lines around the hit). Identical snippets are deduplicated; results are
   cached by snippet hash under `target/jev-carveout-cache.jsonl`, so
   re-runs only pay for new/changed snippets.

2. `jev score` classification (https://github.com/TypeSafe/jev-cli). Each
   unique snippet is scored 0..3 against ordered levels from "general
   rule" to "likely carve-out". Model output is a judgment, not proof:
   `likely`/`ambiguous` rows are review leads; confirm by reading the code
   and, where the reference implementation has a rule, citing it.

Snippets are sent to the provider configured for `jev` (official TypeSafe
API by default). Do not run this over trees containing secrets.

Exit 0 when no `likely` verdicts (score >= 2.5) are found, 1 when any are
(or on transport failure after retries), 2 on local usage/auth errors.
Use `--warn-only` to always exit 0, `--dry-run` to only list candidates,
and `--limit N` to classify just the first N unique snippets.

Examples:
  scripts/classify_carveouts.py --dry-run
  scripts/classify_carveouts.py --limit 20 --out /tmp/opencode/carveouts.jsonl
  scripts/classify_carveouts.py --include-tests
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
DEFAULT_CACHE = ROOT / "target" / "jev-carveout-cache.jsonl"
SKIP_DIRS = {"target", "node_modules", ".git", "apache-flex-sdk-4.16.1-src"}
# Comparator normalization (masking volatile stamps/sizes in blessed-vs-live
# text) matches literals by design; it is not production emission behaviour.
SKIP_FILES = {"crates/golden-harness/src/normalize.rs"}

QUESTION = (
    "In this Rust code snippet, is there a carve-out: behaviour branched or "
    "keyed on a specific test-case id, fixture or file name, input path, "
    "exact byte size/count, or expected output string, instead of a "
    "general rule derived from a specification or reference implementation? "
    "Code that merely contains a config/UI/error-format string, a file "
    "extension check, or test-only data is not emission behaviour."
)
LEVELS = [
    "General rule: behaviour follows a spec/reference rule, no input-specific keying",
    "Benign specific: test fixture, log/error text, config or format constant — not emission behaviour",
    "Ambiguous: may be keyed to a specific case/input, needs human review",
    "Likely carve-out: branch keyed to a case id, fixture/path name, exact size, or expected output",
]

QUESTION_TESTS = (
    "In this Rust test code snippet, is a test expectation keyed to a "
    "specific corpus fixture or case (copied expected output from a "
    "fixture, branching on fixture/case names, or exact fixture byte "
    "sizes), instead of a general property or synthetic input with "
    "rule-derived expectations?"
)
LEVELS_TESTS = [
    "General test: synthetic input, expectations derived from a stated rule or property",
    "Benign specific: a fixture file is loaded only as input data; assertions check general properties",
    "Ambiguous: expectations may be copied from one fixture's output; needs human review",
    "Likely fixture-keyed: assertions hardcode one fixture's exact output, sizes, or names",
]
CASE_REF_RE = re.compile(
    r'\b(?:ls|cm|mu)-[a-z0-9]+(?:-[a-z0-9]+)+\b'
    r'|\b[eqrstuv]\d{2}-[a-z0-9]+(?:-[a-z0-9]+)*\b'
    r'|\bprobed\b[^/\n]*\b\d{3,}\s*B\b'
)

PATTERNS = {
    "case_ref_comment": CASE_REF_RE,
    "case_id_literal": re.compile(r'"[a-z]{1,4}-[a-z0-9]+(?:-[a-z0-9]+)+"'),
    "contains_literal": re.compile(r'\.(?:contains|starts_with|ends_with)\(\s*"'),
    "eq_string_literal": re.compile(r'(?:==|!=)\s*"[^"\n]{3,}"|"[^"\n]{3,}"\s*(?:==|!=)'),
    "magic_number_cmp": re.compile(r'(?:==|!=|>=|<=)\s*\d{3,}\b|\b\d{3,}\s*(?:==|!=|<=|>=)'),
    "input_file_literal": re.compile(r'"[^"\n]*\.(?:mxml|swc|as)"'),
}
FN_RE = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+|async\s+)?fn\s+(\w+)')
WINDOW = 12
MAX_SNIPPET_CHARS = 2400


def rust_files(include_tests, include_generated, tests_only=False):
    bases = [ROOT / "crates"]
    for base in bases:
        for path in sorted(base.rglob("*.rs")):
            rel = path.relative_to(ROOT)
            if SKIP_DIRS.intersection(rel.parts):
                continue
            if str(rel) in SKIP_FILES:
                continue
            if not include_generated and path.name.endswith(".generated.rs"):
                continue
            if tests_only:
                if "tests" in rel.parts:
                    yield path
            elif "src" in rel.parts:
                yield path
            elif include_tests and "tests" in rel.parts:
                yield path


def snippet_for(lines, hit):
    start = max(0, hit - WINDOW)
    end = min(len(lines), hit + WINDOW + 1)
    fn_name = None
    for i in range(hit, max(-1, hit - 80), -1):
        m = FN_RE.match(lines[i])
        if m:
            fn_name = m.group(1)
            start = min(start, i)
            break
    text = "".join(lines[start:end]).strip()
    return fn_name, text[:MAX_SNIPPET_CHARS]


def candidates(include_tests, include_generated, question_set="carveout"):
    seen = {}
    for path in rust_files(include_tests, include_generated, tests_only=(question_set == "test-audit")):
        rel = str(path.relative_to(ROOT))
        try:
            lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
        except OSError:
            continue
        for idx, line in enumerate(lines):
            for pattern_name, pattern in PATTERNS.items():
                if pattern_name == "case_ref_comment":
                    stripped = line.lstrip()
                    if not (stripped.startswith("//") or stripped.startswith("*")):
                        continue
                if not pattern.search(line):
                    continue
                fn_name, snippet = snippet_for(lines, idx)
                prefix = (question_set + "\0") if question_set != "carveout" else ""
                digest = hashlib.sha256((prefix + snippet).encode()).hexdigest()
                key = (digest, pattern_name)
                if key in seen:
                    continue
                seen[key] = {
                    "file": rel,
                    "line": idx + 1,
                    "pattern": pattern_name,
                    "function": fn_name,
                    "snippet": snippet,
                    "hash": digest,
                }
    return [seen[k] for k in sorted(seen, key=lambda k: (seen[k]["file"], seen[k]["line"]))]


def load_cache(cache_path):
    cache = {}
    if cache_path.exists():
        for line in cache_path.read_text(encoding="utf-8").splitlines():
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            cache[(row.get("hash"), row.get("pattern"))] = row
    return cache


def append_cache(cache_path, rows):
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    with cache_path.open("a", encoding="utf-8") as fh:
        for row in rows:
            fh.write(json.dumps(row, sort_keys=True) + "\n")


def jev_score(snippet, question=QUESTION, levels=LEVELS):
    """Return (score, error). Exit 4 (retryable) retries twice."""
    cmd = ["jev", "score", "-q", question, "-s", snippet]
    for level in levels:
        cmd += ["-l", level]
    cmd += ["--value"]
    last_err = None
    for attempt in range(3):
        try:
            proc = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
        except (OSError, subprocess.TimeoutExpired) as exc:
            return None, f"jev invocation failed: {exc}"
        if proc.returncode == 0:
            try:
                return float(proc.stdout.strip()), None
            except ValueError:
                return None, f"unparsable jev output: {proc.stdout!r}"
        last_err = (proc.returncode, proc.stderr.strip()[-300:])
        if proc.returncode == 4 and attempt < 2:
            time.sleep(2 * (attempt + 1))
            continue
        return None, f"jev exit {proc.returncode}: {proc.stderr.strip()[-300:]}"
    return None, f"jev retryable failure persisted: {last_err}"


def verdict_for(score):
    if score >= 2.5:
        return "likely"
    if score >= 1.5:
        return "ambiguous"
    if score >= 0.5:
        return "benign"
    return "general"


def main(argv=None):
    global ROOT
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=pathlib.Path, default=ROOT)
    parser.add_argument("--include-tests", action="store_true", help="also scan crates/*/tests/")
    parser.add_argument("--question-set", choices=["carveout", "test-audit"], default="carveout",
                        help="carveout: emission-behaviour keying (default); test-audit: fixture-keyed test expectations")
    parser.add_argument("--include-generated", action="store_true", help="also scan *.generated.rs")
    parser.add_argument("--dry-run", action="store_true", help="list candidates, make no jev calls")
    parser.add_argument("--limit", type=int, default=None, help="classify only the first N unique snippets")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--out", type=pathlib.Path, default=None, help="JSONL results (default: stdout summary only)")
    parser.add_argument("--warn-only", action="store_true", help="exit 0 even when likely verdicts exist")
    args = parser.parse_args(argv)

    ROOT = args.root.resolve()

    question, levels = (QUESTION_TESTS, LEVELS_TESTS) if args.question_set == "test-audit" else (QUESTION, LEVELS)
    found = candidates(args.include_tests, args.include_generated, args.question_set)
    print(f"candidates: {len(found)} unique snippets", file=sys.stderr)
    if args.dry_run:
        for row in found:
            print(f"{row['file']}:{row['line']} [{row['pattern']}] fn={row['function']}")
        return 0

    cache = load_cache(args.cache)
    todo = []
    results = []
    limited = found if args.limit is None else found[: args.limit]
    for row in limited:
        hit = cache.get((row["hash"], row["pattern"]))
        if hit is not None:
            results.append({**row, "score": hit.get("score"), "verdict": hit.get("verdict", verdict_for(hit.get("score") or 0)), "cached": True})
        else:
            todo.append(row)

    new_rows = []
    errors = 0
    if todo:
        print(f"classifying {len(todo)} snippets via jev ({args.workers} workers)...", file=sys.stderr)
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
            futures = {pool.submit(jev_score, row["snippet"], question, levels): row for row in todo}
            for future in concurrent.futures.as_completed(futures):
                row = futures[future]
                score, error = future.result()
                if error is not None:
                    errors += 1
                    print(f"error {row['file']}:{row['line']}: {error}", file=sys.stderr)
                    results.append({**row, "score": None, "verdict": "error", "error": error})
                    continue
                verdict = verdict_for(score)
                done = {**row, "score": score, "verdict": verdict}
                results.append(done)
                new_rows.append(done)
    if new_rows:
        append_cache(args.cache, new_rows)

    results.sort(key=lambda r: (r["file"], r["line"], r["pattern"]))
    counts = {}
    for row in results:
        counts[row["verdict"]] = counts.get(row["verdict"], 0) + 1
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("w", encoding="utf-8") as fh:
            for row in results:
                fh.write(json.dumps(row, sort_keys=True) + "\n")

    print(f"classified: {len(results)} ({sum(r.get('cached', False) for r in results)} cached, {errors} errors)")
    for verdict in ("likely", "ambiguous", "benign", "general", "error"):
        if counts.get(verdict):
            print(f"  {verdict}: {counts[verdict]}")
    for row in sorted((r for r in results if r["verdict"] == "likely"), key=lambda r: -r["score"]):
        print(f"LIKELY {row['score']:.2f} {row['file']}:{row['line']} [{row['pattern']}] fn={row['function']}")
    for row in results:
        if row["verdict"] == "ambiguous":
            print(f"AMBIG  {row['score']:.2f} {row['file']}:{row['line']} [{row['pattern']}] fn={row['function']}")

    if errors and not args.warn_only:
        return 1
    if counts.get("likely") and not args.warn_only:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
