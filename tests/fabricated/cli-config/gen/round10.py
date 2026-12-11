#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Tenth-round cli-config cases: Application/Module subclasses as the main
class (style pipeline in PreLink).

Only the standard library is used.

Usage: uv run --script round10.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import write_case  # noqa: E402

MY_APP = """package {
import mx.core.Application;
public class MyApp extends Application {
    public function MyApp() { super(); }
}
}
"""

MY_MOD = """package {
import mx.modules.Module;
public class MyMod extends Module {
    public function MyMod() { super(); }
}
}
"""


def emit(root: Path) -> int:
    n = 0

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False) -> None:
        nonlocal n
        from common import HELLO_AS  # noqa: E402
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare)
        n += 1

    add("z01-app-main", [], "main class extends halo Application",
        {"MyApp.as": MY_APP}, "MyApp.as")
    add("z02-module-main", [], "main class extends Module",
        {"MyMod.as": MY_MOD}, "MyMod.as")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} round-10 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
