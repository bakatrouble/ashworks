#!/usr/bin/env python3
"""Sidecar allow-list for verified Java-parity-maintenance functions.

An entry suppresses audit/classifier findings for ONE function body, and only
while three things still hold:

1. the entry names a current `(file, name, body hash)` in the Rust source;
2. it carries a Java citation (`path/To.java:line`) that resolves in the
   bundled SDK source;
3. the body hash still matches the source — any edit makes the entry stale,
   the finding reappears, and the checker exits non-zero.

This is deliberately separate from known-divergences.tsv, fingerprint.json,
golden-harness canonicalizers and size/whitespace masks: those files must not
be edited, and none of them gates this list.

Entry format (one JSON object per line in scripts/parity-allowlist.jsonl):

    {"file": "crates/flex-media/src/java_hash.rs", "name": "java_abs",
     "hash": "<sha256 of function body>", "citation": "modules/.../AtEmbed.java:395",
     "reason": "Math.abs(int) semantics for mangled names"}

Usage:
  python3 scripts/parity_allowlist.py --check
  python3 scripts/classify_byte_parity.py --src --allowlist scripts/parity-allowlist.jsonl
"""

import argparse
import hashlib
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from test_quality import ROOT  # noqa: E402

DEFAULT_PATH = ROOT / "scripts" / "parity-allowlist.jsonl"
DEFAULT_RULES_PATH = ROOT / "scripts" / "parity-rules.jsonl"
DEFAULT_CACHE = ROOT / "target" / "jev-byte-parity-cache.jsonl"
SDK_ROOT = ROOT / "apache-flex-sdk-4.16.1-src"
CITATION_RE = re.compile(r"^(?P<path>.+\.java):(?P<line>[1-9]\d*)$")
REQUIRED = ("file", "name", "hash", "citation", "reason")
RULE_REQUIRED = ("id", "citation", "name_regex", "verdicts", "expected_matches",
                 "expected_crates")
SRC_KIND = "choice-src"
SRC_QVER = "parity-maintenance-src-v2"


def load(path):
    """Return (entries, parse_errors) from a JSONL allow-list."""
    entries, errors = [], []
    if not path.is_file():
        return entries, errors
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError as exc:
            errors.append(f"{path}:{number}: invalid JSON: {exc}")
            continue
        if not isinstance(row, dict):
            errors.append(f"{path}:{number}: entry must be an object")
            continue
        entries.append(row)
    return entries, errors


def resolve_java(citation):
    """Resolve a citation to an SDK Java source line; return (ok, message)."""
    m = CITATION_RE.match(citation.strip()) if isinstance(citation, str) else None
    if not m:
        return False, f"citation must be 'path/To.java:line', got {citation!r}"
    rel, line_no = m.group("path"), int(m.group("line"))
    if "/" in rel:
        path = SDK_ROOT / rel
    else:
        matches = list(SDK_ROOT.rglob(rel))
        if len(matches) != 1:
            return False, f"Java file {rel!r} resolves to {len(matches)} files; give a full path"
        path = matches[0]
    if not path.is_file():
        return False, f"Java source not found: {rel}"
    lines = path.read_text(encoding="utf-8", errors="ignore").splitlines()
    if line_no > len(lines):
        return False, f"{rel}:{line_no} is past end of file ({len(lines)} lines)"
    if not lines[line_no - 1].strip():
        return False, f"{rel}:{line_no} is blank"
    return True, ""


def row_digest(row):
    """Body hash for a current-function row in either classifier shape.

    `all_src` rows carry "hash"; `source_functions` rows carry "body"
    (hash it the same way `all_src` does). Rows with neither return None.
    """
    digest = row.get("hash")
    if isinstance(digest, str) and digest:
        return digest
    body = row.get("body")
    if isinstance(body, str):
        return hashlib.sha256(body.encode()).hexdigest()
    return None


def validate(entries, current):
    """Check entries against current (file, name, hash) triples.

    Returns a list of {entry, status, message}; status is ok/stale/invalid.
    Rows with neither "hash" nor "body" are skipped, so a shape mismatch
    reports entries stale instead of crashing with KeyError.
    """
    known = set()
    for row in current:
        digest = row_digest(row)
        if row.get("file") and row.get("name") and digest:
            known.add((row["file"], row["name"], digest))
    out = []
    for entry in entries:
        missing = [field for field in REQUIRED if not entry.get(field)]
        if missing:
            out.append({"entry": entry, "status": "invalid",
                        "message": f"missing fields: {', '.join(missing)}"})
            continue
        key = (entry["file"], entry["name"], entry["hash"])
        if key not in known:
            out.append({"entry": entry, "status": "stale",
                        "message": "body hash no longer matches any current function with this name"})
            continue
        ok, message = resolve_java(entry["citation"])
        out.append({"entry": entry, "status": "ok" if ok else "invalid",
                    "message": message})
    return out


def mask_map(validated):
    """Map (file, hash) -> entry for entries whose status is ok."""
    return {
        (row["entry"]["file"], row["entry"]["hash"]): row["entry"]
        for row in validated if row["status"] == "ok"
    }


def load_verdicts(cache_path=DEFAULT_CACHE):
    """Body-hash -> jev verdict for the current production question."""
    verdicts = {}
    if cache_path.is_file():
        for line in cache_path.read_text(encoding="utf-8").splitlines():
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            if row.get("kind") == SRC_KIND and row.get("qver") == SRC_QVER:
                verdicts[row.get("hash")] = row.get("verdict")
    return verdicts


def rule_matches(fn, rule):
    """True when one function's BODY (not its doc comments) fits the rule.

    Hash-only rows (`all_src` shape) carry no body to match against, so
    they never match instead of raising KeyError; `--check` supplies
    enriched rows via `current_functions()`.
    """
    if not re.search(rule["name_regex"], fn.get("name", "")):
        return False
    body = fn.get("body")
    if not isinstance(body, str):
        return False
    if not all(re.search(pat, body) for pat in rule.get("body_all", [])):
        return False
    alternatives = rule.get("body_any", [])
    if alternatives and not any(re.search(pat, body) for pat in alternatives):
        return False
    return not any(re.search(pat, body) for pat in rule.get("forbid", []))


def validate_rules(rules, functions, verdicts):
    """Check generic rules against current functions; fail loudly on drift."""
    out = []
    for rule in rules:
        missing = [field for field in RULE_REQUIRED if field not in rule]
        if missing:
            out.append({"rule": rule, "status": "invalid", "matched": [],
                        "message": f"missing fields: {', '.join(missing)}"})
            continue
        ok, message = resolve_java(rule["citation"])
        if not ok:
            out.append({"rule": rule, "status": "invalid", "matched": [],
                        "message": message})
            continue
        matched = [fn for fn in functions if rule_matches(fn, rule)]
        masked = [fn for fn in matched if verdicts.get(row_digest(fn)) in rule["verdicts"]]
        hits = [(fn.get("file"), fn.get("line"), fn.get("name")) for fn in masked]
        problems = []
        if len(masked) != rule["expected_matches"]:
            problems.append(
                f"expected {rule['expected_matches']} matches, got {len(masked)}"
            )
        crates = sorted({
            fn["file"].split("/")[1] for fn in masked
            if isinstance(fn.get("file"), str) and "/" in fn["file"]
        })
        if crates != sorted(rule["expected_crates"]):
            problems.append(f"expected crates {rule['expected_crates']}, got {crates}")
        if len(masked) > rule.get("cap", 50):
            problems.append(f"exceeded cap {rule['cap']}")
        out.append({
            "rule": rule, "matched": hits,
            "status": "invalid" if problems else "ok",
            "message": "; ".join(problems) if problems else "",
        })
    return out


def validate_rules_with_hashes(rules, functions, verdicts):
    """Like validate_rules, but retains body hashes for the mask map."""
    results = validate_rules(rules, functions, verdicts)
    for row in results:
        targets = set(map(tuple, row["matched"]))
        row["hashes"] = {
            digest for fn in functions
            if (fn.get("file"), fn.get("line"), fn.get("name")) in targets
            for digest in (row_digest(fn),) if digest
        }
    return results


def mask_from_rules(validated_rules):
    out = {}
    for row in validated_rules:
        if row["status"] != "ok":
            continue
        for file, _line, _name in row["matched"]:
            for digest in row.get("hashes", ()):
                out[(file, digest)] = {
                    "id": row["rule"]["id"], "citation": row["rule"]["citation"],
                }
    return out


def current_functions():
    """All production functions in one enriched shape; classifier imported lazily.

    `all_src` rows carry "hash" but discard the body, which `rule_matches`
    needs; `source_functions` rows carry "body" but no hash. Return rows
    with both, from the same `crates/*/src/**/*.rs` population `all_src`
    scans, so `validate` and rule validation consume one shape.
    """
    from classify_byte_parity import source_functions  # noqa: PLC0415

    out = []
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        for fn in source_functions(path, min_lines=1):
            out.append({
                **fn,
                "hash": hashlib.sha256(fn["body"].encode()).hexdigest(),
            })
    return out


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="validate the allow-list and rules")
    parser.add_argument("--path", type=pathlib.Path, default=DEFAULT_PATH)
    parser.add_argument("--rules", type=pathlib.Path, default=DEFAULT_RULES_PATH)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE,
                        help="jev verdict cache for rule validation (worktrees: pass the seeded cache)")
    args = parser.parse_args(argv)
    if not args.check:
        parser.error("give --check")

    functions = current_functions() if (args.path.is_file() or args.rules.is_file()) else []
    verdicts = load_verdicts(args.cache)
    entries, errors = load(args.path)
    results = validate(entries, functions) if entries else []
    rules, rule_errors = load(args.rules)
    rule_results = validate_rules_with_hashes(rules, functions, verdicts) if rules else []
    counts = {"ok": 0, "stale": 0, "invalid": 0}
    for row in results:
        counts[row["status"]] += 1
        if row["status"] != "ok":
            entry = row["entry"]
            print(f"{row['status']}: {entry.get('file')}:{entry.get('name')} — {row['message']}")
    rule_counts = {"ok": 0, "invalid": 0}
    for row in rule_results:
        rule_counts[row["status"]] += 1
        rule = row["rule"]
        print(f"rule {rule['id']}: {len(row['matched'])} matched"
              + (f" — {row['message']}" if row["message"] else ""))
        for file, line, name in row["matched"]:
            print(f"  {file}:{line} {name}")
    for error in errors + rule_errors:
        print(error)
    print(json.dumps({
        "entries": len(entries), "statuses": counts, "parse_errors": len(errors),
        "rules": len(rules), "rule_statuses": rule_counts,
        "rule_parse_errors": len(rule_errors),
    }, sort_keys=True))
    ok = (not errors and not rule_errors and not counts["stale"]
          and not counts["invalid"] and not rule_counts["invalid"])
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
