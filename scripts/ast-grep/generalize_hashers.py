#!/usr/bin/env python3
"""Generalize HashMap/HashSet params over `S: BuildHasher`.

Tier-3 ast-grep-py transform (evidence in README.md).
For each function whose preceding attribute carries
`clippy::implicit_hasher`, append `, S` to every
`HashMap<K, V>` / `HashSet<T>` parameter type (one
shared `S` per function) and add an
`S: std::hash::BuildHasher` generic parameter
(merged into an existing generic list when present).
Signature-node byte splices only; bodies, return
types and locals are untouched (compiler-guided fixes
follow for forwarding sites).
"""
from pathlib import Path

from ast_grep_py import SgRoot

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/ffdec-lib/src"
TOKEN = "clippy::implicit_hasher"


def hash_type_edits(text):
    """Insertion offsets (relative) for ', S' in param types."""
    edits = []
    i = 0
    while True:
        hits = [text.find("HashMap<", i), text.find("HashSet<", i)]
        starts = [h for h in hits if h >= 0]
        if not starts:
            return edits
        start = min(starts)
        lt = start + text[start:].index("<")
        depth = 0
        k = lt
        while k < len(text):
            if text[k] == "<":
                depth += 1
            elif text[k] == ">":
                depth -= 1
                if depth == 0:
                    break
            k += 1
        inner = text[lt + 1 : k]
        args = 1
        d = 0
        for ch in inner:
            if ch == "<":
                d += 1
            elif ch == ">":
                d -= 1
            elif ch == "," and d == 0:
                args += 1
        want = 2 if text[start:].startswith("HashMap") else 1
        if args == want:
            edits.append(k)
        i = k + 1


def target_fn(siblings, idx):
    j = idx + 1
    while j < len(siblings) and siblings[j].kind() in (
        "attribute_item",
        "line_comment",
        "comment",
    ):
        j += 1
    if j < len(siblings) and siblings[j].kind() == "function_item":
        return siblings[j]
    return None


def process_file(path):
    text = path.read_text()
    if TOKEN not in text:
        return 0
    root = SgRoot(text, lang="rust").root()
    abs_edits = []

    def visit(node):
        children = [c for c in node.children() if c.is_named()]
        for idx, child in enumerate(children):
            if child.kind() in ("attribute_item", "inner_attribute_item") and (
                TOKEN in child.text()
            ):
                fn = target_fn(children, idx)
                if fn is None:
                    continue
                params = fn.field("parameters")
                if params is not None:
                    for c in params.children():
                        if c.kind() == "parameter":
                            for rel in hash_type_edits(c.text()):
                                pos = c.range().start.index + rel
                                abs_edits.append((pos, pos, ", S"))
                generics = fn.field("generics")
                name_node = fn.field("name")
                if generics is not None and "BuildHasher" in generics.text():
                    continue
                if generics is not None and generics.text().strip() not in ("", "<>"):
                    pos = generics.range().end.index - 1
                    abs_edits.append((pos, pos, ", S: std::hash::BuildHasher"))
                elif name_node is not None:
                    pos = name_node.range().end.index
                    abs_edits.append((pos, pos, "<S: std::hash::BuildHasher>"))
            visit(child)

    visit(root)
    if not abs_edits:
        return 0
    for s, e, r in sorted(abs_edits, reverse=True):
        text = text[:s] + r + text[e:]
    path.write_text(text)
    return len(abs_edits)


def main():
    total = 0
    for path in sorted(SRC.rglob("*.rs")):
        total += process_file(path)
    print(f"applied {total} edits")


if __name__ == "__main__":
    main()
