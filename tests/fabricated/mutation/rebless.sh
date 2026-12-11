#!/usr/bin/env bash
# Regenerate expected fingerprints for the fabricated mutation corpus.
#
# Replays every kept case in tests/fabricated/mutation/cases through the
# reference mxmlc (binary SDK, never ant-built) and rewrites fingerprint.json.
# Usage: tests/fabricated/mutation/rebless.sh [--check] [--ids a,b]
set -u
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
exec python3 "$ROOT/tests/fabricated/mutation/gen/rebless.py" "$@"
