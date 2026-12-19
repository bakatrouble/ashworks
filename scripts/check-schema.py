#!/usr/bin/env python3
"""Drift check for the generated flex-config schema (FLEX-309).

Regenerates crates/flex-config/src/strict/schema.generated.rs from
the Apache Flex 4.16.1 Java config classes (tools/scrape_schema.py)
and exits 1 if the checked-in file differs. Extra args (e.g.
--sdk-src DIR) are forwarded to the scraper. Requires rustfmt on
PATH (the scraper formats its output with it).
"""

import pathlib
import subprocess
import sys


def main():
    repo_root = pathlib.Path(__file__).resolve().parent.parent
    scraper = repo_root / "tools" / "scrape_schema.py"
    proc = subprocess.run(
        [sys.executable, str(scraper), "--check", *sys.argv[1:]],
        cwd=repo_root,
    )
    return proc.returncode


if __name__ == "__main__":
    raise SystemExit(main())
