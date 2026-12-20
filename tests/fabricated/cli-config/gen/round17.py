#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate config-corpus round 17 cases (FLEX-46 review follow-up).

Two driver-surface cases that pin external-library semantics without a
file-name heuristic: a renamed copy of the player globals declared via
`<external-library-path>` must seed `Object` (reference exit 0), while an
unrelated SWC declared in the same slot must not (reference exit 1,
`Object` undefined). Standard library only; the global SWC bytes are
copied from the reference SDK frameworks at generation time.

Usage: uv run --script round17.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

XML = '<?xml version="1.0"?>\n'
HELLO_OBJECT = """package {
public class Hello {
    public var o:Object;
    public function Hello() { o = new Object(); }
    public function run():String { return String(o); }
}
}
"""


def emit(root: Path, flex_home: str) -> int:
    globals_swc = Path(flex_home) / "frameworks/libs/player/11.1/playerglobal.swc"
    liba = Path(__file__).resolve().parents[2] / "link-swc/assets/libA.swc"
    write_case(
        root,
        "g95-renamed-globals-external",
        {
            "Hello.as": HELLO_OBJECT,
            "mini.xml": XML + "<flex-config><compiler><external-library-path>"
            "<path-element>custom-globals.swc</path-element>"
            "</external-library-path></compiler></flex-config>\n",
            "custom-globals.swc": globals_swc.read_bytes(),
        },
        ["-load-config=mini.xml"],
        "renamed player globals declared as external library; Object resolves",
    )
    # A SWC literally named `playerglobal.swc` but with unrelated
    # definitions: the reference only sees its catalog, so `Object`
    # stays undefined. A filename-based port would seed the SDK globals.
    write_case(
        root,
        "g97-fake-playerglobal-name",
        {
            "Hello.as": HELLO_OBJECT,
            "mini.xml": XML + "<flex-config><compiler><external-library-path>"
            "<path-element>playerglobal.swc</path-element>"
            "</external-library-path></compiler></flex-config>\n",
            "playerglobal.swc": liba.read_bytes(),
        },
        ["-load-config=mini.xml"],
        "filename playerglobal.swc with unrelated catalog; Object stays undefined",
    )
    write_case(
        root,
        "g96-nonglobal-external",
        {
            "Hello.as": HELLO_OBJECT,
            "mini.xml": XML + "<flex-config><compiler><external-library-path>"
            "<path-element>other.swc</path-element>"
            "</external-library-path></compiler></flex-config>\n",
            "other.swc": liba.read_bytes(),
        },
        ["-load-config=mini.xml"],
        "unrelated SWC declared as external library; Object stays undefined",
    )
    return 3


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"round17: wrote {n} cases to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
