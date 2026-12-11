#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate help/version/dump-config/misc cli-config cases.

Covers Mxmlc.processHelp (every help keyword family), -version
interception (with and without other inputs), -dump-config output,
-benchmark timings, warning/error interplay (-warnings=false with a
warning-producing combo), and the no-arguments brief. Only the standard
library is used.

Usage: uv run --script helpinfo.py --out <staging-dir>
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
            bare: bool = False, names_only: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare, names_only)
        n += 1

    # -version interception.
    add("h01-version", ["-version"], "version only", None, None, True)
    add("h02-version-with-target", ["-version", "Hello.as"],
        "version wins over target")
    add("h03-version-with-bad", ["-version", "-no-such-option"],
        "version wins over bad option", None, None, True)

    # -help keyword families (each prints a different usage slice).
    add("h04-help-bare", ["-help"], "bare help", None, None, True)
    add("h05-help-list", ["-help", "list"], "option list", None, None, True)
    add("h06-help-syntax", ["-help", "syntax"], "syntax text",
        None, None, True)
    add("h07-help-advanced", ["-help", "advanced", "aliases"],
        "advanced sorted by alias", None, None, True)
    add("h08-help-details", ["-help", "details"], "full details",
        None, None, True)
    add("h09-help-topic", ["-help", "debug"], "single topic",
        None, None, True)
    add("h10-help-multi-topic", ["-help", "locale", "warnings"],
        "two topics", None, None, True)
    add("h11-help-nomatch", ["-help", "asdoc"], "no keywords matched",
        None, None, True)
    add("h12-help-dashes", ["-help", "-debug"], "dashes stripped",
        None, None, True)
    add("h13-help-with-target", ["-help", "Hello.as"],
        "help wins over target")
    add("h14-help-with-bad", ["-help", "-no-such-option"],
        "help wins over bad option")
    add("h15-long-help", ["--help", "compiler"], "double-dash help",
        None, None, True)

    # -dump-config paths.
    add("h16-dump", ["-dump-config=dump.xml"], "config dump")
    add("h17-dump-bad-target", ["-dump-config=dump.xml", "-no-such-option"],
        "dump plus bad option", None, "Hello.as", True)
    add("h18-dump-default-config",
        ["-dump-config=dump.xml",
         "-compiler.debug=true", "-locale=en_US"],
        "dump reflects overrides", None, "Hello.as", False, True)

    # Misc Mxmlc paths.
    add("h19-no-args", [], "no arguments at all", None, None, True)
    add("h20-benchmark", ["-benchmark"], "benchmark timings")
    add("h21-warnings-off-hides",
        ["-warnings=false", "-as3=false", "-es=true", "-strict=true"],
        "master switch hides the es/strict warning")
    add("h22-es-strict-ok",
        ["-as3=false", "-es=true", "-strict=false"],
        "es without strict, no warning")
    add("h23-licenses-file", ["-licenses.license=prod,SN1",
                              "-licenses.license=dev,SN2"],
        "license list append")
    add("h24-incremental", ["-compiler.incremental=true"])
    add("h25-doc-flag", ["-compiler.doc=true"], "doc flag on mxmlc")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} help/info cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
