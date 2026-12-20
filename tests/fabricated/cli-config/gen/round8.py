#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Eighth-round cli-config cases: the last reachable probes (help/help-list,
advanced define-family details, scriptRecursionLimit metadata, def-less SWC
includes, avmplus without output).

Only the standard library is used.

Usage: uv run --script round8.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

NODEF_CATALOG = """<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions>
    <swc version="1.2"/>
    <flex version="4.16.1" build="20171115"/>
  </versions>
  <features>
    <feature-script-deps/>
    <feature-files/>
  </features>
  <libraries>
    <library path="library.swf">
      <script name="NoDefSym" mod="123" width="100">
      </script>
    </library>
  </libraries>
  <files>
  </files>
</swc>
"""

HELLO_BAD_SR = """package {
[SWF(scriptRecursionLimit="many")]
public class HelloBadSr {
    public function HelloBadSr() {}
}
}
"""


def nodef_swc() -> bytes:
    import io
    import zipfile
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("catalog.xml", NODEF_CATALOG)
        z.writestr("library.swf", b"FWS" + b"\x00" * 64)
    return buf.getvalue()


def emit(root: Path, flex_home: str) -> int:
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

    add("y00-help-help-list", ["-help", "help", "list"],
        "help var with a big print set", None, None, True)
    add("y01-help-details-adv-define", ["-help", "details", "advanced",
                                       "define"],
        "advanced define details", None, None, True)
    add("y02-help-details-adv-keep",
        ["-help", "details", "advanced", "keep-as3-metadata"],
        "advanced keep-as3-metadata details", None, None, True)
    add("y03-help-details-adv-css",
        ["-help", "details", "advanced", "defaults-css-files"],
        "advanced defaults-css-files details", None, None, True)
    add("y04-help-details-adv-inc",
        ["-help", "details", "advanced",
         "disable-incremental-optimizations"],
        "advanced incremental details", None, None, True)
    add("y05-swfbad-sr", [], "unparsable scriptRecursionLimit",
        {"HelloBadSr.as": HELLO_BAD_SR}, "HelloBadSr.as")
    add("y06-include-nodef",
        ["-includes=NoDefSym", "-compiler.library-path=nodef.swc"],
        "include of a def-less swc script",
        {"nodef.swc": nodef_swc(), "UseIt.as": "package {\npublic class UseIt {\n"
         " public function UseIt() {}\n}\n}\n"}, "UseIt.as")
    add("y07-avmplus-noout-exe", ["-projector=avmplus.exe"],
        "console projector, default exe output",
        {"avmplus.exe": "stub-exe-bytes"}, "Hello.as", True)
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} round-8 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
