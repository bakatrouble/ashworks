#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.10"
# dependencies = []
# ///
"""Keep-generated diff: ours vs the reference `mxmlc -keep` output.

Compares `tests/snapshots/gen/blessed/<case>.as` against the reference
`*-generated.as` under ``--keep-dir`` (default ``/tmp/opencode/keep``,
populated from the binary SDK — never checked into the repo) with
``diff -U0``.

Only the two volatile header lines are masked (``Source:`` — the staged
source path — and ``Time:`` — the compile timestamp, which honours
``SOURCE_DATE_EPOCH`` in our emitter). Everything else must match
byte-for-byte, so the expected total for the 20 comparable cases is 0.
The 5 blessed-rejecting MXML cases have no reference ``-generated.as``
(and no ours-snapshot) and report as N/A.

Usage:
    python3 crates/flex-mxml/tests/keep_generated_diff.py [--keep-dir DIR]
"""

from __future__ import annotations

import argparse
import difflib
import glob
import os
import re
import sys

COMPANION_HINTS = (
    "FlexInit",
    "SystemManager",
    "WatcherSetupUtil",
    "binding-generated",
    "ResourceBundle",
)

SOURCE_RE = re.compile(r"^ \*  Source:.*$")
TIME_RE = re.compile(r"^ \*  Time:.*$")


def mask(text: str) -> str:
    out = []
    for line in text.splitlines():
        if SOURCE_RE.match(line):
            out.append(" *  Source:     <MASKED>")
        elif TIME_RE.match(line):
            out.append(" *  Time:       <MASKED>")
        else:
            out.append(line)
    return "\n".join(out) + ("\n" if text.endswith("\n") else "")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--keep-dir", default="/tmp/opencode/keep")
    ap.add_argument(
        "--snap-dir",
        default=os.path.join(
            os.path.dirname(os.path.abspath(__file__)), "snapshots", "gen", "blessed"
        ),
    )
    args = ap.parse_args()

    total = 0
    comparable = 0
    for case in sorted(os.listdir(args.keep_dir)):
        gdir = os.path.join(args.keep_dir, case, "generated")
        if not os.path.isdir(gdir):
            continue
        ours = os.path.join(args.snap_dir, case + ".as")
        refs = glob.glob(os.path.join(gdir, "*-generated.as"))
        mains = [
            r
            for r in refs
            if not any(h in os.path.basename(r) for h in COMPANION_HINTS)
        ]
        if not os.path.exists(ours) or not mains:
            print(f"{case}: N/A (no comparable pair)")
            continue
        ref = sorted(mains)[0]
        with open(ours, encoding="utf-8") as f:
            ours_masked = mask(f.read())
        with open(ref, encoding="utf-8") as f:
            ref_masked = mask(f.read())
        ours_lines = ours_masked.splitlines()
        ref_lines = ref_masked.splitlines()
        udiff = list(
            difflib.unified_diff(ours_lines, ref_lines, "ours", "reference", n=0)
        )
        changed = sum(
            1
            for line in udiff
            if (line.startswith("+") and not line.startswith("+++"))
            or (line.startswith("-") and not line.startswith("---"))
        )
        total += changed
        comparable += 1
        print(f"{case}: {changed} (ref {os.path.basename(ref)})")
    print(f"TOTAL {total} over {comparable} comparable cases")
    return 0 if total == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
