#!/usr/bin/env python3
"""Classify Java-parity-maintenance code (tests and production).

Companion to scripts/test_quality.py. That audit flags exact-string
assertions as verbose/excessive, but in this repo exact bytes are often the
behaviour under test (SWF tag streams, ABC encodings, digests, generated
Java source). --report/--all asks jev which flagged TESTS pin byte parity.

--src/--src-all asks a different question of PRODUCTION functions: does the
function exist mainly to match the Java reference rather than to implement
an independent feature? The target is parity-maintenance machinery —
sorting to Java's order, tie-breaking, hashing/digests, canonical forms,
stable iteration order, name/order derivation and byte encodings — not just
byte literals. Such code looks arbitrary in isolation and is easy to "clean
up" into behaviour-changing code, so it is flagged for review.

--src prefilters on deterministic signals; --src-all scores every function
at or above --min-lines. Judgments cache by body hash and question version
in target/jev-byte-parity-cache.jsonl.

Usage:
  scripts/classify_byte_parity.py --dry-run --report ~/tmp/testquality-full.jsonl
  scripts/classify_byte_parity.py --report ~/tmp/testquality-full.jsonl --limit 20
  scripts/classify_byte_parity.py --all --workers 8 --out ~/tmp/byte-parity.jsonl
  scripts/classify_byte_parity.py --src --dry-run
  scripts/classify_byte_parity.py --src --workers 8 --out ~/tmp/src-parity-maintenance.jsonl

Production verdicts can be masked by scripts/parity-allowlist.jsonl: a sidecar
entry names (file, name, body hash) plus a Java file:line citation, and
self-invalidates when the function body changes. Run
`python3 scripts/parity_allowlist.py --check` to validate it independently;
stale or invalid entries make both commands exit non-zero.

Jev verdicts are review leads, not proof: parity_only marks code that needs
human confirmation before change, not a ban on changing it. Use --dry-run
(no API calls) to inspect the deterministic signals first.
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
from parity_allowlist import (  # noqa: E402
    DEFAULT_PATH as ALLOWLIST_DEFAULT,
    load as load_allowlist,
    mask_map as allowlist_mask,
    validate as validate_allowlist,
)
from test_quality import FN_RE, ROOT, brace_span, test_functions  # noqa: E402

DEFAULT_CACHE = ROOT / "target" / "jev-byte-parity-cache.jsonl"
QUESTIONS = {
    "test": "byte-parity-v1",
    "src": "parity-maintenance-src-v2",
}
QUESTION_TEST = (
    "Does this Rust unit test pin byte-level parity with a Java compiler "
    "reference? Choose byte_parity when the exact bytes, byte counts, hex "
    "digests, ABC/SWF tag encodings, or byte-for-byte generated source ARE "
    "the behaviour under test and weakening the assertion would lose "
    "coverage. Choose incidental when an exact string is only a convenient "
    "way to assert a semantic result. Choose mixed when both are pinned. "
    "Choose none when there is no byte-level assertion."
)
QUESTION_SRC = (
    "Does this Rust PRODUCTION function exist mainly to reproduce the Java "
    "compiler reference's exact behaviour, rather than to implement an "
    "independent feature? Choose parity_only when its sorting order, tie-"
    "breaking, hash/digest, canonical form, stable iteration order, name or "
    "byte encoding is dictated by Java and removing or 'simplifying' it "
    "would only break equality with the Java compiler. Choose parity_mixed "
    "when it has a real functional purpose but that ordering/hashing/"
    "encoding is shaped by Java parity. Choose semantic when it is ordinary "
    "implementation logic and any literal is incidental. Choose none when "
    "neither applies."
)
QUESTIONS_TEXT = {"test": QUESTION_TEST, "src": QUESTION_SRC}
OPTIONS = {
    "test": {
        "byte_parity": "Exact bytes/encoding/source text are the behaviour under test",
        "incidental": "Exact string is incidental to a semantic behaviour",
        "mixed": "Both byte parity and semantic behaviour are pinned",
        "none": "No byte-level assertion at all",
    },
    "src": {
        "parity_only": "Exists solely to match Java ordering/hashing/canonical form/encoding",
        "parity_mixed": "Has a functional purpose, but Java parity shapes its order/hash/encoding",
        "semantic": "Ordinary implementation; parity is not its purpose",
        "none": "No Java-parity behaviour in this function",
    },
}

BYTE_WORDS = (
    "byte", "bytes", "size", "digest", "checksum", "hash", "fingerprint",
    "tag", "opcode", "abc", "swf", "hex", "encoded", "encoding", "content",
    "link-report", "tag-stream", "abc-hash", "report",
)
BYTE_RE = re.compile(r"\b0x[0-9a-fA-F]{2,}\b|\b[0-9a-fA-F]{16,}\b")
BYTE_LIT_RE = re.compile(r'b"|Vec<u8>|as_bytes\(|\.to_le_bytes\(|\.to_be_bytes\(')
LONG_STR_RE = re.compile(r'"[^"\n]{30,}"')
CASE_ID_RE = re.compile(
    r"\b(?:cm-[a-z0-9-]+|mu-as-[a-z0-9-]+|as3-[a-z]-[a-z0-9-]+|"
    r"[vqut]\d{2}-[a-z0-9-]+|x\d+\.fxg|ls-c[a-z0-9-]*)", re.IGNORECASE,
)
MAGIC_COUNT_RE = re.compile(
    r"\b(?:size|len|length|count|capacity|width|height|version|bytes?|swf_version|tag)\b"
    r"\s*(?:==|=|:)\s*(?:0x[0-9a-fA-F]+|\d{2,})"
)
# Machinery that often exists only to reproduce Java's exact behaviour:
# its shape looks arbitrary without the reference implementation.
PARITY_PATTERNS = {
    "sort": re.compile(
        r"\.sort(?:_unstable)?(?:_by|_by_key)?\b|\bsort(?:_by|_by_key)?\s*\("
        r"|\bbinary_search_by\b|\.cmp\(|\btotal_cmp\b|\bReverse\("
    ),
    "hash": re.compile(
        r"\bhash(?:er|ing|code|_code)?\b|DefaultHasher|java_hash|fnv|xxhash"
        r"|\bcrc\d*|\bsha\d*|\bmd5\b|\bdigest\b|write_[ui](?:8|16|32|64)\("
    ),
    "canonical": re.compile(
        r"\bcanonical\w*|\bcanon\w*|\bnormaliz\w*|\bdedup\w*|\bstable\w*"
        r"|\bfingerprint\w*"
    ),
    "order": re.compile(
        r"\bbinary_search\b|\.rev\(\)|\.insert\(0\s*,|\.enumerate\(\)"
        r"|\bOrdering\b|\bOrd\b|\bEq\b|\bHash\b|\border(?:ing|ed)?\b"
    ),
    "java_hash_math": re.compile(
        r"wrapping_mul\(\s*31\s*\)|encode_utf16\(\)|>>\s*16\)|\^\s*\(h\s*>>"
    ),
    "java_ref": re.compile(
        r"\bjava\b|\bJDK\b|\breference\b|\bparity\b|byte[- ]for[- ]byte"
        r"|reference[- ]order|emission[- ]order", re.IGNORECASE,
    ),
}


def signals(snippet, scope="test"):
    low = snippet.lower()
    hexes = len(BYTE_RE.findall(snippet))
    byte_lits = len(BYTE_LIT_RE.findall(snippet))
    out = {
        "byte_words": sorted({w for w in BYTE_WORDS if re.search(r"\b" + re.escape(w) + r"\b", low)}),
        "hex_or_digest_literals": hexes,
        "byte_literals": byte_lits,
        "exact_long_strings": len(LONG_STR_RE.findall(snippet)),
        "deterministic_hint": hexes > 0 or byte_lits > 0,
    }
    if scope == "src":
        out["case_ids"] = len(CASE_ID_RE.findall(snippet))
        out["hardcoded_counts"] = len(MAGIC_COUNT_RE.findall(snippet))
        # "in order to" is ordinary prose, not ordering machinery.
        order_text = re.sub(r"\bin order to\b", " ", snippet, flags=re.IGNORECASE)
        out["parity_machinery"] = sorted(
            name for name, pat in PARITY_PATTERNS.items()
            if pat.search(order_text if name == "order" else snippet)
        )
        out["src_hint"] = bool(
            out["deterministic_hint"] or out["case_ids"] or out["hardcoded_counts"]
            or out["parity_machinery"]
        )
    return out


def snippet_index(paths, scope="test", min_lines=1):
    out = {}
    by_name = {}
    for rel in sorted(set(paths)):
        path = ROOT / rel
        if not path.is_file():
            continue
        fns = source_functions(path, min_lines) if scope == "src" else test_functions(path)
        for fn in fns:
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


def source_functions(path, min_lines=1):
    """Enumerate production `fn` bodies (methods included) with brace spans."""
    lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
    out = []
    i = 0
    while i < len(lines):
        m = FN_RE.match(lines[i])
        if not m:
            i += 1
            continue
        end = brace_span(lines, i)
        body_lines = lines[i:end + 1]
        if len(body_lines) >= min_lines:
            # Doc comments and attributes immediately above the signature are
            # part of the review context: they often carry the Java citation.
            context = []
            j = i - 1
            while j >= 0 and lines[j].lstrip().startswith(("///", "//!", "#[")):
                context.append(lines[j])
                j -= 1
            context.reverse()
            out.append({
                "file": str(path.relative_to(ROOT)), "line": i + 1, "name": m.group(1),
                "lines": len(body_lines), "body": "".join(body_lines),
                "snippet": "".join(context + body_lines)[:3500],
            })
        i = end + 1
    return out


def all_src(min_lines=8, hint_only=True):
    rows = []
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        for fn in source_functions(path, min_lines):
            sig = signals(fn["snippet"], scope="src")
            if hint_only and not sig["src_hint"]:
                continue
            rows.append({
                "file": fn["file"], "line": fn["line"], "name": fn["name"],
                "hash": hashlib.sha256(fn["body"].encode()).hexdigest(),
                "reasons": ["src-signal" if hint_only else "src-all"],
                "scope": "src",
            })
    return rows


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


def jev_choice(snippet, scope="test", retries=3):
    label = "PRODUCTION FUNCTION" if scope == "src" else "UNIT TEST"
    state = f"RUST {label} ({snippet[:3500]}):\n{snippet[:3500]}"
    cmd = ["jev", "choice", "-q", QUESTIONS_TEXT[scope], "-s", "-"]
    for key, desc in OPTIONS[scope].items():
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


def classify(row, index, by_name, cache, cache_path, mask=None):
    scope = row.get("scope", "test")
    fn = find_fn(index, by_name, row["file"], row["line"], row["name"])
    sig = signals(fn.get("snippet", "") if fn else "", scope)
    body_hash = hashlib.sha256(fn["body"].encode()).hexdigest() if fn else row.get("hash")
    qver = QUESTIONS[scope]
    kind = "choice" if scope == "test" else "choice-src"
    key = (kind, body_hash, qver)
    hit = cache.get(key)
    if hit:
        verdict, confidence, error = hit.get("verdict"), hit.get("confidence"), hit.get("error")
    else:
        snippet = fn.get("snippet", "") if fn else ""
        if not snippet:
            verdict, confidence, error = None, None, f"{scope} body not found in source"
        else:
            verdict, confidence, error = jev_choice(snippet, scope)
        if not error:
            with cache_path.open("a", encoding="utf-8") as handle:
                handle.write(json.dumps({
                    "kind": kind, "hash": body_hash, "qver": qver,
                    "verdict": verdict, "confidence": confidence,
                }, sort_keys=True) + "\n")
    entry = (mask or {}).get((row["file"], body_hash)) if scope == "src" else None
    return {
        "scope": scope, "file": row["file"], "line": row["line"], "name": row["name"],
        "hash": body_hash, "verdict": verdict, "confidence": confidence,
        "signals": sig, "reasons": row.get("reasons", []),
        "allowlisted": bool(entry),
        "allowlist_citation": entry["citation"] if entry else None,
        "error": error,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--report", type=pathlib.Path, help="JSONL from scripts/test_quality.py")
    parser.add_argument("--all", action="store_true", help="classify every active unit test")
    parser.add_argument("--src", action="store_true", help="production functions with byte-parity signals")
    parser.add_argument("--src-all", action="store_true", help="all production functions >= --min-lines")
    parser.add_argument("--min-lines", type=int, default=8, help="--src-all minimum function length")
    parser.add_argument("--dry-run", action="store_true", help="signals only, no jev calls")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--allowlist", type=pathlib.Path, default=ALLOWLIST_DEFAULT,
                        help="sidecar allow-list for verified Java-parity functions (src only)")
    parser.add_argument("--out", type=pathlib.Path, help="write JSONL results here")
    args = parser.parse_args(argv)
    modes = [bool(args.all or args.report), args.src, args.src_all]
    if sum(modes) != 1:
        parser.error("give exactly one of --report/--all, --src, --src-all")

    scope = "src" if (args.src or args.src_all) else "test"
    if args.src or args.src_all:
        rows = all_src(args.min_lines if args.src_all else 1, hint_only=args.src)
    else:
        rows = all_tests() if args.all else load_report(args.report)
        for row in rows:
            row["scope"] = "test"
    if args.limit is not None:
        rows = rows[:args.limit]
    index, by_name = snippet_index(
        [r["file"] for r in rows], scope, args.min_lines if args.src_all else 1,
    )
    if args.dry_run:
        for row in rows:
            fn = find_fn(index, by_name, row["file"], row["line"], row["name"])
            print(json.dumps({
                "scope": scope, "file": row["file"], "name": row["name"],
                "found": bool(fn),
                "signals": signals(fn.get("snippet", "") if fn else "", scope),
            }, sort_keys=True))
        return 0

    cache_path = args.cache
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    cache = load_cache(cache_path)
    mask, statuses, parse_errors = {}, [], []
    if scope == "src" and args.allowlist:
        entries, parse_errors = load_allowlist(args.allowlist)
        statuses = validate_allowlist(entries, all_src(min_lines=1, hint_only=False))
        mask = allowlist_mask(statuses)
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        results = list(pool.map(
            lambda r: classify(r, index, by_name, cache, cache_path, mask), rows,
        ))

    counts = {}
    errors = 0
    for row in results:
        key = row["error"] or row["verdict"] or "unknown"
        counts[key] = counts.get(key, 0) + 1
        if row["error"]:
            errors += 1
    masked = sum(1 for row in results if row["allowlisted"])
    stale = [row for row in statuses if row["status"] == "stale"]
    invalid = [row for row in statuses if row["status"] == "invalid"]
    for row in stale + invalid:
        entry = row["entry"]
        print(f"allowlist {row['status']}: {entry.get('file')}:{entry.get('name')} — {row['message']}",
              file=sys.stderr)
    errors += len(stale) + len(invalid) + len(parse_errors)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("w", encoding="utf-8") as handle:
            for row in results:
                handle.write(json.dumps(row, sort_keys=True) + "\n")
    if scope == "src":
        flagged = sum(
            1 for row in results
            if not row["allowlisted"] and row["verdict"] in ("parity_only", "parity_mixed")
        )
    else:
        flagged = counts.get("byte_parity", 0) + counts.get("mixed", 0)
    print(json.dumps({
        "total": len(results), "verdicts": counts, "errors": errors,
        "flagged": flagged, "masked": masked,
        "allowlist_stale": len(stale), "allowlist_invalid": len(invalid),
    }, sort_keys=True))
    return 0 if not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
