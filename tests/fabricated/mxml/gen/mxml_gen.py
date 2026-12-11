#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Deterministic valid-MXML case generator for the mxml fabrication area.

Emits small self-contained cases (each a dir with Main.mxml plus optional
support files and case.json). Case bodies live in valid_core.py (v01-v13)
and valid_more.py (v14-v27); this module only drives them.

Usage: uv run --script mxml_gen.py --out <staging-dir> [--seed N]
Only the standard library is used.
"""

from __future__ import annotations

import argparse
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from mxml_common import DOT_PNG, case  # noqa: E402
from valid_core import build_valid_a  # noqa: E402
from valid_more import build_valid_b  # noqa: E402
from valid_round3 import build_valid_c  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True, help="staging dir for generated cases")
    ap.add_argument("--seed", type=int, default=20261211)
    args = ap.parse_args()
    root = Path(args.out)
    rng = random.Random(args.seed)
    made = 0
    for cid, files, extra in build_valid_a(rng) + build_valid_b(rng) + build_valid_c(rng):
        case(root, cid, files, extra)
        if cid in ("v15-attr-types", "v24-embed"):
            (root / cid / "dot.png").write_bytes(DOT_PNG)
        made += 1
    print(f"wrote {made} valid cases to {root} (a={len(build_valid_a(rng))} "
          f"b={len(build_valid_b(rng))} c={len(build_valid_c(random.Random(args.seed)))})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
