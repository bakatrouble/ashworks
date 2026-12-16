#!/usr/bin/env python3
"""Reachability-guided coverage toolkit entry point."""
from __future__ import annotations

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit.cli import main  # noqa: E402

if __name__ == "__main__":
    raise SystemExit(main())
