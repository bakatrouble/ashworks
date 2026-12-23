#!/usr/bin/env python3
"""Bucket cargo compiler diagnostics by kind, for bulk-fix batches.

Usage:
  cargo check -p <crate> --message-format=json 2>/dev/null | scripts/cargo-errors.py [options]
  scripts/cargo-errors.py [options] < saved.json

Options:
  --level error|warning   diagnostics level to bucket (default: error)
  --top N                 buckets to list (default: 25)
  --files N               files listed per bucket (default: 5)
  --sites CODE_OR_TEXT    print every file:line for buckets whose key contains it
  --by code|message       bucket key: error code (E0599) or normalized message

Read-only: it never edits source. Message normalization replaces quoted
names and numbers so identical shapes land in one bucket.
"""
import argparse
import collections
import json
import re
import sys

QUOTED = re.compile(r"`[^`]*`")
NUMBER = re.compile(r"\b\d+\b")


def normalize(message: str) -> str:
    return NUMBER.sub("N", QUOTED.sub("`_`", message))


def primary_site(diag: dict) -> str:
    for span in diag.get("spans", []):
        if span.get("is_primary"):
            return f"{span['file_name']}:{span['line_start']}"
    return "?"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--level", default="error")
    ap.add_argument("--top", type=int, default=25)
    ap.add_argument("--files", type=int, default=5)
    ap.add_argument("--sites", default=None)
    ap.add_argument("--by", choices=("code", "message"), default="code")
    args = ap.parse_args()

    buckets = collections.defaultdict(list)
    seen = set()
    for line in sys.stdin:
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") != "compiler-message":
            continue
        diag = msg["message"]
        if diag.get("level") != args.level:
            continue
        text = diag.get("message", "")
        if text.startswith("aborting due to") or "warning" in text and "emitted" in text:
            continue
        site = primary_site(diag)
        key_id = (site, text)
        if key_id in seen:
            continue
        seen.add(key_id)
        code = (diag.get("code") or {}).get("code") or "nocode"
        key = code if args.by == "code" else f"{code} {normalize(text)}"
        buckets[key].append((site, text))

    total = sum(len(v) for v in buckets.values())
    print(f"{total} {args.level}(s) in {len(buckets)} bucket(s)")
    ranked = sorted(buckets.items(), key=lambda kv: -len(kv[1]))
    for key, items in ranked[: args.top]:
        files = collections.Counter(site.rsplit(":", 1)[0] for site, _ in items)
        print(f"\n{len(items):6d}  {key}")
        print(f"        e.g. {items[0][1][:140]}")
        for path, n in files.most_common(args.files):
            print(f"        {n:5d}  {path}")
    if args.sites:
        print()
        for key, items in ranked:
            if args.sites in key:
                for site, text in sorted(items):
                    print(f"{site}  {text[:120]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
