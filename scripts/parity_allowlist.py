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
SDK_ROOT = ROOT / "apache-flex-sdk-4.16.1-src"
CITATION_RE = re.compile(r"^(?P<path>.+\.java):(?P<line>[1-9]\d*)$")
REQUIRED = ("file", "name", "hash", "citation", "reason")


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


def validate(entries, current):
    """Check entries against current (file, name, hash) triples.

    Returns a list of {entry, status, message}; status is ok/stale/invalid.
    """
    # Rows come in two shapes: all_src rows carry "hash", while
    # source_functions rows carry "body" (hash it the same way all_src
    # does). Rows with neither key are skipped, so a shape mismatch
    # reports entries stale instead of crashing with KeyError.
    known = set()
    for row in current:
        digest = row.get("hash")
        if digest is None and isinstance(row.get("body"), str):
            digest = hashlib.sha256(row["body"].encode()).hexdigest()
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


def current_functions():
    """All production function identities; imports the classifier lazily."""
    from classify_byte_parity import all_src  # noqa: PLC0415

    return all_src(min_lines=1, hint_only=False)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="validate the allow-list")
    parser.add_argument("--path", type=pathlib.Path, default=DEFAULT_PATH)
    args = parser.parse_args(argv)
    if not args.check:
        parser.error("give --check")

    entries, errors = load(args.path)
    results = validate(entries, current_functions()) if entries else []
    counts = {"ok": 0, "stale": 0, "invalid": 0}
    for row in results:
        counts[row["status"]] += 1
        if row["status"] != "ok":
            entry = row["entry"]
            print(f"{row['status']}: {entry.get('file')}:{entry.get('name')} — {row['message']}")
    for error in errors:
        print(error)
    print(json.dumps({"entries": len(entries), "statuses": counts,
                      "parse_errors": len(errors)}, sort_keys=True))
    return 0 if not errors and not counts["stale"] and not counts["invalid"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
