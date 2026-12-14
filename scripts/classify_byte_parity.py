#!/usr/bin/env python3
"""Classify unit tests that pin byte-level parity with the Java reference.

Companion to scripts/test_quality.py. That audit deliberately flags exact
string assertions as verbose/excessive, but in this repo exact bytes are
often the behaviour under test (SWF tag streams, ABC encodings, digests,
generated Java source). This script asks jev which flagged tests actually
pin byte parity, so a slimming pass knows what must stay byte-exact.

Input is either the JSONL report from test_quality.py (default) or --all
for every active unit test. Each (test, question version) judgment is
cached by the test body hash in target/jev-byte-parity-cache.jsonl.

Usage:
  scripts/classify_byte_parity.py --dry-run --report ~/tmp/testquality-full.jsonl
  scripts/classify_byte_parity.py --report ~/tmp/testquality-full.jsonl --limit 20
  scripts/classify_byte_parity.py --all --workers 8 --out ~/tmp/byte-parity.jsonl

Jev verdicts are review leads, not proof: a byte_parity verdict means the
test needs human confirmation before slimming, not that a change is banned.
Use --dry-run (no API calls) to inspect the deterministic signals first.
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

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from test_quality import ROOT, test_functions  # noqa: E402

DEFAULT_CACHE = ROOT / "target" / "jev-byte-parity-cache.jsonl"
QUESTION_VERSION = "byte-parity-v1"
QUESTION = (
    "Does this Rust unit test pin byte-level parity with a Java compiler "
    "reference? Choose byte_parity when the exact bytes, byte counts, hex "
    "digests, ABC/SWF tag encodings, or byte-for-byte generated source ARE "
    "the behaviour under test and weakening the assertion would lose "
    "coverage. Choose incidental when an exact string is only a convenient "
    "way to assert a semantic result. Choose mixed when both are pinned. "
    "Choose none when there is no byte-level assertion."
)
OPTIONS = {
    "byte_parity": "Exact bytes/encoding/source text are the behaviour under test",
    "incidental": "Exact string is incidental to a semantic behaviour",
    "mixed": "Both byte parity and semantic behaviour are pinned",
    "none": "No byte-level assertion at all",
}

BYTE_WORDS = (
    "byte", "bytes", "size", "digest", "checksum", "hash", "fingerprint",
    "tag", "opcode", "abc", "swf", "hex", "encoded", "encoding", "content",
    "link-report", "tag-stream", "abc-hash", "report",
)
BYTE_RE = re.compile(r"\b0x[0-9a-fA-F]{2,}\b|\b[0-9a-fA-F]{16,}\b")
BYTE_LIT_RE = re.compile(r'b"|Vec<u8>|as_bytes\(|\.to_le_bytes\(|\.to_be_bytes\(')
LONG_STR_RE = re.compile(r'"[^"\n]{30,}"')


def signals(snippet):
    low = snippet.lower()
    return {
        "byte_words": sorted({w for w in BYTE_WORDS if re.search(r"\b" + re.escape(w) + r"\b", low)}),
        "hex_or_digest_literals": len(BYTE_RE.findall(snippet)),
        "byte_literals": len(BYTE_LIT_RE.findall(snippet)),
        "exact_long_strings": len(LONG_STR_RE.findall(snippet)),
        "deterministic_hint": (
            len(BYTE_RE.findall(snippet)) > 0
            or len(BYTE_LIT_RE.findall(snippet)) > 0
        ),
    }


def snippet_index(paths):
    out = {}
    by_name = {}
    for rel in sorted(set(paths)):
        path = ROOT / rel
        if not path.is_file():
            continue
        for fn in test_functions(path):
            out[(fn["file"], fn["line"], fn["name"])] = fn
            by_name.setdefault((fn["file"], fn["name"]), []).append(fn)
    return out, by_name


def find_fn(index, by_name, file, line, name):
    """Reports from an earlier commit can carry stale line numbers."""
    fn = index.get((file, line, name))
    if fn:
        return fn
    candidates = by_name.get((file, name), [])
    if not candidates:
        return None
    return min(candidates, key=lambda c: abs(c["line"] - line))


def load_report(path):
    if not path:
        return []
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        row = json.loads(line)
        if all(k in row for k in ("file", "line", "name")):
            rows.append(row)
    return rows


def all_tests():
    rows = []
    for path in sorted((ROOT / "crates").rglob("tests/unit/**/*.rs")):
        for fn in test_functions(path):
            if fn["skipped_snapshot"]:
                continue
            body = fn["body"]
            rows.append({
                "file": fn["file"], "line": fn["line"], "name": fn["name"],
                "hash": hashlib.sha256(body.encode()).hexdigest(),
                "reasons": ["all"],
            })
    return rows


def load_cache(path):
    cache = {}
    if path.is_file():
        for line in path.read_text(encoding="utf-8").splitlines():
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            key = (row.get("kind"), row.get("hash"), row.get("qver"))
            cache[key] = row
    return cache


def jev_choice(snippet, retries=3):
    state = f"RUST UNIT TEST ({snippet[:3500]}):\n{snippet[:3500]}"
    cmd = ["jev", "choice", "-q", QUESTION, "-s", "-"]
    for key, desc in OPTIONS.items():
        cmd += ["-o", f"{key}={desc}"]
    last = None
    for attempt in range(retries):
        try:
            proc = subprocess.run(cmd, input=state, capture_output=True, text=True, timeout=180)
        except (OSError, subprocess.TimeoutExpired) as exc:
            return None, None, f"jev invocation failed: {exc}"
        if proc.returncode == 0:
            try:
                answer = json.loads(proc.stdout)["answers"]["answer"]
                return answer["choice"], answer.get("confidence"), None
            except (ValueError, KeyError, TypeError) as exc:
                return None, None, f"unparsable jev output: {exc}"
        last = (proc.returncode, proc.stderr.strip()[-300:])
        if proc.returncode == 4 and attempt < retries - 1:
            time.sleep(2 * (attempt + 1))
            continue
        return None, None, f"jev exit {proc.returncode}: {last[1]}"
    return None, None, f"jev retryable failure persisted: {last}"


def classify(row, index, by_name, cache, cache_path):
    fn = find_fn(index, by_name, row["file"], row["line"], row["name"])
    sig = signals(fn.get("snippet", "") if fn else "")
    body_hash = hashlib.sha256(fn["body"].encode()).hexdigest() if fn else row.get("hash")
    key = ("choice", body_hash, QUESTION_VERSION)
    hit = cache.get(key)
    if hit:
        verdict, confidence, error = hit.get("verdict"), hit.get("confidence"), hit.get("error")
    else:
        snippet = fn.get("snippet", "") if fn else ""
        if not snippet:
            verdict, confidence, error = None, None, "test body not found in source"
        else:
            verdict, confidence, error = jev_choice(snippet)
        if not error:
            with cache_path.open("a", encoding="utf-8") as handle:
                handle.write(json.dumps({
                    "kind": "choice", "hash": body_hash, "qver": QUESTION_VERSION,
                    "verdict": verdict, "confidence": confidence,
                }, sort_keys=True) + "\n")
    return {
        "file": row["file"], "line": row["line"], "name": row["name"],
        "hash": body_hash, "verdict": verdict, "confidence": confidence,
        "signals": sig, "reasons": row.get("reasons", []),
        "error": error,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--report", type=pathlib.Path, help="JSONL from scripts/test_quality.py")
    parser.add_argument("--all", action="store_true", help="classify every active unit test")
    parser.add_argument("--dry-run", action="store_true", help="signals only, no jev calls")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--out", type=pathlib.Path, help="write JSONL results here")
    args = parser.parse_args(argv)
    if not args.all and not args.report:
        parser.error("give --report or --all")

    rows = all_tests() if args.all else load_report(args.report)
    if args.limit is not None:
        rows = rows[:args.limit]
    index, by_name = snippet_index([r["file"] for r in rows])
    if args.dry_run:
        for row in rows:
            fn = find_fn(index, by_name, row["file"], row["line"], row["name"])
            print(json.dumps({
                "file": row["file"], "name": row["name"],
                "found": bool(fn),
                "signals": signals(fn.get("snippet", "") if fn else ""),
            }, sort_keys=True))
        return 0

    cache_path = args.cache
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    cache = load_cache(cache_path)
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        results = list(pool.map(lambda r: classify(r, index, by_name, cache, cache_path), rows))

    counts = {}
    errors = 0
    for row in results:
        key = row["error"] or row["verdict"] or "unknown"
        counts[key] = counts.get(key, 0) + 1
        if row["error"]:
            errors += 1
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("w", encoding="utf-8") as handle:
            for row in results:
                handle.write(json.dumps(row, sort_keys=True) + "\n")
    print(json.dumps({
        "total": len(results), "verdicts": counts, "errors": errors,
        "byte_parity_flagged": counts.get("byte_parity", 0) + counts.get("mixed", 0),
    }, sort_keys=True))
    return 0 if not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
