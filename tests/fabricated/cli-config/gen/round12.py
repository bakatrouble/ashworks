#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Twelfth-round cli-config cases: the last reachable singles (missing
target, projector fallback, file-specs help, qualified selectors,
multi-contributor metadata, unreadable projector).

Only the standard library is used.

Usage: uv run --script round12.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402


def emit(root: Path) -> int:
    n = 0

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare)
        n += 1

    add("z01-missing-target", ["NoSuch.as"], "target not on disk",
        None, None, True)
    add("z02-projector-missing", ["-projector=nosuchfile"],
        "unresolvable projector falls back", None, "Hello.as", True)
    add("z03-help-filespecs", ["-help", "file-specs"],
        "file-specs help", None, None, True)
    add("z04-qualified-selectors",
        ["-compiler.qualified-type-selectors=false"])
    add("z05-metadata-multi",
        ["-metadata.contributor=Alice", "-metadata.contributor=Bob",
         "-metadata.language=en", "-metadata.language=fr"])
    add("z06-projector-unreadable", ["-projector=/root/.profile"],
        "unreadable projector file", None, "Hello.as", True)
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} round-12 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
