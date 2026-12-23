#!/bin/sh
# Ranked megastruct survey for crates/ffdec-lib/src:
# per-type field/method/impl-line counts, borrowed
# argument bundles, and mechanical-split names.
# The syn scan test (megastruct_scan_test) is the
# gate; this script is the human-readable table
# (set CARGO_TARGET_DIR to reuse a warm target).
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

MEGASTRUCT_PRINT=1 cargo nextest run -p ffdec-lib --test unit \
    -E 'test(megastruct_scan)' --no-capture 2>/dev/null \
    | sed -n '/megastruct survey:/,$p'
