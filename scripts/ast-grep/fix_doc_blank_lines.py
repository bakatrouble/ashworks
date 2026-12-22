#!/usr/bin/env python3
"""Remove blank lines between doc comments and items.

Tier-3 ast-grep-py transform (evidence in README.md):
`clippy::empty_line_after_doc_comments` emits no
spans/suggestions, and blank lines are invisible to
ast-grep patterns. A doc attachment chain is a
`///` line_comment followed by zero or more attached
`attribute_item` siblings (no blank gaps inside the
chain); if the gap between the chain end and the
next item contains a blank line, splice one blank
line out by byte range. Doc-comment nodes include
their trailing newline, so for them a blank line is
a gap starting with another newline; after an
attribute it is a `\n<ws>\n` sequence.
"""
import re
import sys
from pathlib import Path

from ast_grep_py import SgRoot

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/ffdec-lib/src"
DRY = "--dry-run" in sys.argv


def gap_blank(prev_kind, gap):
    """(is_blank, replacement_gap) for a chain-end gap."""
    if prev_kind == "line_comment":
        stripped = gap.lstrip(" \t")
        if stripped.startswith("\n"):
            return True, gap[gap.index("\n") + 1 :]
        return False, gap
    m = re.search(r"\n[ \t]*\n", gap)
    if m:
        return True, gap[: m.start()] + "\n" + gap[m.end() :]
    return False, gap


def link_blank(prev_kind, gap):
    """True if the gap itself contains a blank line."""
    blank, _ = gap_blank(prev_kind, gap)
    return blank


def collect(node, text, edits):
    children = [c for c in node.children() if c.is_named()]
    # Chain state: index of doc comment start, or None.
    chain = False
    prev = None
    for child in children:
        if prev is not None and chain:
            gap = text[prev.range().end.index : child.range().start.index]
            blank, repl = gap_blank(prev.kind(), gap)
            if blank:
                edits.append(
                    (prev.range().end.index, child.range().start.index, repl)
                )
        # Update chain state for the next gap.
        if child.kind() == "line_comment" and child.text().startswith("///"):
            chain = True
        elif child.kind() == "attribute_item":
            if prev is not None and chain:
                gap = text[prev.range().end.index : child.range().start.index]
                if link_blank(prev.kind(), gap):
                    chain = False
            # else: attributes outside a doc chain do not start one.
        else:
            chain = False
        prev = child
    # Blank line between an outer attribute and its item
    # (left when a neighbouring sole-lint attribute was
    # deleted): same splice, attribute-anchored.
    for prev, nxt in zip(children, children[1:]):
        if prev.kind() == "attribute_item" and nxt.kind() not in (
            "attribute_item",
            "line_comment",
        ):
            gap = text[prev.range().end.index : nxt.range().start.index]
            blank, repl = gap_blank("attribute_item", gap)
            if blank:
                edits.append(
                    (prev.range().end.index, nxt.range().start.index, repl)
                )
    for child in children:
        collect(child, text, edits)


def process(path):
    text = path.read_text()
    root = SgRoot(text, lang="rust").root()
    edits = []
    collect(root, text, edits)
    if DRY:
        return len(edits)
    if not edits:
        return 0
    edits = sorted(set(edits), reverse=True)
    for start, end, repl in edits:
        text = text[:start] + repl + text[end:]
    path.write_text(text)
    return len(edits)


def main():
    total = 0
    for path in sorted(SRC.rglob("*.rs")):
        total += process(path)
    print(f"{'would remove' if DRY else 'removed'} {total} blank lines")


if __name__ == "__main__":
    main()
