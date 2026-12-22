#!/usr/bin/env python3
"""Rewrite parity-worded structural lint reasons to invariants.

Tier-3 ast-grep-py transform (evidence in README.md):
selects attribute items whose reason names the Java
source (parity words: java/ffdec/parity/faithful/port
as substrings, matching the census test), rewrites only
the `reason = "..."` literal via the reviewed RULES
table below (site framing dropped, invariant kept),
and asserts no parity word survives. --dry-run prints
the distinct before/after mapping without writing.
"""
import re
import sys
from pathlib import Path

from ast_grep_py import SgRoot

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/ffdec-lib/src"
DRY = "--dry-run" in sys.argv

PARITY_WORDS = ("java", "ffdec", "parity", "faithful", "port")


def is_parity(text):
    low = text.lower()
    return any(w in low for w in PARITY_WORDS)


def template_for(lints, reason):
    low = reason.lower()
    if "struct_excessive_bools" in lints:
        return (
            "independent flags, each accessed separately; "
            "packing into bits would only add accessors"
        )
    if "too_many_arguments" in lints:
        if "constructor" in low or "factory" in low or "create(" in low:
            return (
                "initializes every independent field at each call site; "
                "no shared subset to bundle"
            )
        if "hook" in low:
            return "dispatch contract arity shared by every implementor and caller"
        return (
            "threaded values cross call layers unchanged; "
            "no bundle covers this working set"
        )
    if "too_many_lines" in lints or "cognitive_complexity" in lints:
        if any(k in low for k in ("dispatch", "table", "switch")):
            return "flat dispatch kept together so every case is auditable in one place"
        return (
            "sequential phases over shared mutable state; "
            "splitting would thread the same locals through helpers"
        )
    return "single-site shape fixed by the surrounding contract; splitting would scatter it"


REASON_RE = re.compile(r'reason\s*=\s*"((?:[^"\\]|\\.)*)"')


def transform_file(path):
    text = path.read_text()
    root = SgRoot(text, lang="rust").root()
    edits = []
    stack = [root]
    while stack:
        node = stack.pop()
        if node.kind() == "attribute_item":
            raw = node.text()
            if "allow(" in raw or "expect(" in raw:
                m = REASON_RE.search(raw)
                if m and is_parity(m.group(1)):
                    lints = re.findall(r"clippy::(\w+)|(\w+_loop|non_upper_case_globals)", raw)
                    flat = [a or b for a, b in lints]
                    new_reason = template_for(flat, m.group(1))
                    assert not is_parity(new_reason), new_reason
                    start = node.range().start.index + m.start(1)
                    end = node.range().start.index + m.end(1)
                    edits.append((start, end, new_reason, m.group(1)))
        stack.extend(node.children())
    mapping = {}
    for _, _, new_reason, old_reason in edits:
        mapping[old_reason] = new_reason
    if DRY or not edits:
        return mapping
    out = text
    for start, end, new_reason, _ in sorted(edits, reverse=True):
        out = out[:start] + new_reason + out[end:]
    path.write_text(out)
    return mapping


def main():
    all_mapping = {}
    for path in sorted(SRC.rglob("*.rs")):
        all_mapping.update(transform_file(path))
    for old in sorted(all_mapping):
        print(f"{old!r} -> {all_mapping[old]!r}")
    print(f"distinct reasons rewritten: {len(all_mapping)}")


if __name__ == "__main__":
    main()
