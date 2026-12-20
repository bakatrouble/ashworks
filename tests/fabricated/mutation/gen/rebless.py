#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Regenerate expected fingerprints for the fabricated mutation corpus.

Replays every kept case in tests/fabricated/mutation/cases through the
reference mxmlc (binary SDK, never ant-built) and rewrites fingerprint.json.
Coverage-delta fields are selection-time values and are preserved; only the
reference-observable fields (exit, stdout/stderr, hashes, SWF tags,
link-report hash) are refreshed.

Usage: uv run --script rebless.py [--check] [--ids a,b]
Env: FLEX_HOME. Only the standard library is used.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import run_compile  # noqa: E402

ROOT = Path(__file__).resolve().parents[4]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true",
                    help="verify fingerprints, do not write")
    ap.add_argument("--ids", default="",
                    help="comma-separated case ids (default: all)")
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    flex_home = os.environ.get("FLEX_HOME", args.flex_home)
    cases = ROOT / "tests/fabricated/mutation/cases"
    only = [s for s in args.ids.split(",") if s] or None
    n_ok, n_bad = 0, 0
    for cdir in sorted(cases.iterdir()):
        if not cdir.is_dir() or (only and cdir.name not in only):
            continue
        meta = json.loads((cdir / "case.json").read_text(encoding="utf-8"))
        work = Path(os.environ.get("TMPDIR", "/tmp")) / "mut-rebless" / cdir.name
        if work.exists():
            shutil.rmtree(work)
        work.mkdir(parents=True, exist_ok=True)
        for src in cdir.iterdir():
            if src.name in ("case.json", "fingerprint.json"):
                continue
            shutil.copy2(src, work / src.name)
        saved = json.loads((cdir / "fingerprint.json").read_text())
        fp = run_compile(work, meta, flex_home, 180, None,
                         bool(saved.get("link_sizes_masked")))
        fresh = dict(saved)
        fresh.update({
            "command": ["mxmlc"] + list(meta.get("extra_args", [])) + [meta["main"]],
            "exit": fp["exit"], "stdout_norm": fp["stdout"],
            "stderr_norm": fp["stderr"],
            "stdout_norm_sha256": hashlib.sha256(fp["stdout"].encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(fp["stderr"].encode()).hexdigest(),
            "swf_tags": fp["swf_tags"], "swf_abc_sha256": fp["swf_abc_sha256"],
            "link_report_sha256": fp["link_report_sha256"],
        })
        if fresh == saved:
            n_ok += 1
        elif args.check:
            n_bad += 1
            print(f"MISMATCH {cdir.name}")
        else:
            (cdir / "fingerprint.json").write_text(json.dumps(fresh, indent=1) + "\n")
            n_ok += 1
    print(f"{'verified' if args.check else 'reblessed'} {n_ok} cases"
          + (f", {n_bad} mismatched" if args.check else ""))
    return 1 if args.check and n_bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
