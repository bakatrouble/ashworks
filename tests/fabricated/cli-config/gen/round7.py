#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Seventh-round cli-config cases: details/help branches for advanced and
aliased vars, the help/help list self-reference, the default-var flag, and
the remaining concrete probes.

Only the standard library is used.

Usage: uv run --script round7.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

ADV_TOPICS = [
    "accessible", "context-root", "omit-trace-statements",
    "show-actionscript-warnings", "verbose-stacktraces", "isolate-styles",
    "allow-source-path-overlap", "disable-incremental-optimizations",
    "report-invalid-styles", "show-unused-type-selector-warnings",
    "show-invalid-css-property-warnings", "show-shadowed-device-font-warnings",
    "show-binding-warnings", "show-dependency-warnings",
    "show-deprecation-warnings", "use-resource-bundle-metadata",
    "enable-runtime-design-layers", "mobile", "advanced-telemetry",
    "keep-generated-actionscript", "strict", "theme",
]

DETAIL_TOPICS = [
    "metadata", "fonts", "namespace", "services", "licenses", "frames",
    "theme", "define", "dump-config", "file-specs",
]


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

    add("w00-help-help-list", ["-help", "help", "list"],
        "help var with a big print set", None, None, True)
    add("w01-help-details-filespecs", ["-help", "details", "file-specs"],
        "default-var flag branch", None, None, True)
    for i, topic in enumerate(ADV_TOPICS):
        add(f"w{i + 2:02d}-help-details-adv-{topic}",
            ["-help", "details", topic],
            f"advanced details for {topic}", None, None, True)
    base = len(ADV_TOPICS) + 2
    for i, topic in enumerate(DETAIL_TOPICS):
        add(f"w{base + i:02d}-help-details-{topic}",
            ["-help", "details", topic],
            f"detailed help for {topic}", None, None, True)
    fw = flex_home + "/frameworks/libs/framework.swc"
    add("w40-rsl-domain-real",
        ["-rsl-domain=" + fw + ",current",
         "-runtime-shared-library-path=" + fw + ",http://e.com/fw.swf"],
        "valid application domain on a linked swc")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} round-7 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
