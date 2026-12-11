#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Thirteenth-round cli-config cases: a self-sufficient metadata-free
config (the stock flex-config always sets metadata) and the mxml
qualified-type-selectors toggle under its real prefix.

Only the standard library is used.

Usage: uv run --script round13.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

MINIFULL = """<?xml version="1.0"?>
<flex-config>
  <compiler>
    <debug>true</debug>
    <external-library-path>
      <path-element>{playerglobalHome}/{targetPlayerMajorVersion}.{targetPlayerMinorVersion}/playerglobal.swc</path-element>
    </external-library-path>
    <library-path>
      <path-element>{playerglobalHome}/{targetPlayerMajorVersion}.{targetPlayerMinorVersion}</path-element>
    </library-path>
  </compiler>
  <target-player>11.1</target-player>
  <swf-version>14</swf-version>
</flex-config>
"""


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

    body = {"minifull.xml": MINIFULL, "Hello.as": HELLO_AS}
    write_case(root, "m01-minifull", body, ["-load-config=minifull.xml"],
               "self-sufficient config without metadata", "Hello.as",
               False, True)
    n += 1
    add("m02-qualified-selectors",
        ["-compiler.mxml.qualified-type-selectors=false"])
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} round-13 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
