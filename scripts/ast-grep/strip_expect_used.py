#!/usr/bin/env python3
"""Strip one lint token from lint attributes.

Tier-3 ast-grep-py transform (evidence in README.md):
multi-node ast-grep patterns do not span attribute
token lists, so this script selects `attribute_item`
nodes by kind + exact token segment, splits the
attribute body on top-level commas (string-aware),
drops the named lint segment (default
`clippy::expect_used`), deletes sole-lint attributes
(inner `#![...]` included), and splices byte ranges
back-to-front per file.
"""
import sys
from pathlib import Path

from ast_grep_py import SgRoot

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/ffdec-lib/src"
TOKEN = sys.argv[1] if len(sys.argv) > 1 else "clippy::expect_used"


def split_top_level(body):
    parts = []
    depth = 0
    in_str = False
    start = 0
    i = 0
    while i < len(body):
        c = body[i]
        if in_str:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                in_str = False
        elif c == '"':
            in_str = True
        elif c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == "," and depth == 0:
            parts.append(body[start:i])
            start = i + 1
        i += 1
    parts.append(body[start:])
    return parts


def rewrite_attr(text):
    """Return replacement attribute text, or '' to delete."""
    inner = text.index("(") + 1
    outer = text.rindex(")")
    head = text[:inner]
    body = text[inner:outer]
    parts = [p.strip() for p in split_top_level(body)]
    kept = [p for p in parts if p and p != TOKEN]
    lints = [p for p in kept if not p.startswith("reason")]
    if not lints:
        return ""
    return head + ", ".join(kept) + ")]"


def process(path):
    text = path.read_text()
    root = SgRoot(text, lang="rust").root()
    edits = []
    nodes = root.find_all({"rule": {"kind": "attribute_item"}})
    nodes += root.find_all({"rule": {"kind": "inner_attribute_item"}})
    for node in nodes:
        attr = node.text()
        if TOKEN not in attr:
            continue
        if "allow(" not in attr and "expect(" not in attr:
            continue
        rng = node.range()
        edits.append((rng.start.index, rng.end.index, rewrite_attr(attr)))
    if not edits:
        return 0
    for start, end, repl in sorted(edits, reverse=True):
        text = text[:start] + repl + text[end:]
    path.write_text(text)
    return len(edits)


def main():
    total = 0
    for path in sorted(SRC.rglob("*.rs")):
        total += process(path)
    print(f"rewrote {total} attributes")


if __name__ == "__main__":
    main()
