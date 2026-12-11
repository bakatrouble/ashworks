#!/usr/bin/env bash
# Regenerate expected fingerprints for fabricated AS3 cases from the reference
# binary SDK (never ant-built). Usage:
#   tests/fabricated/as3/rebless.sh             # re-bless all cases
#   tests/fabricated/as3/rebless.sh --check     # verify, do not write
#   tests/fabricated/as3/rebless.sh --ids a,b   # only these cases
# Env: FLEX_HOME (default /home/user/Applications/apache-flex-sdk-4.16.1-bin).
set -u
cd "$(dirname "$0")/../../.."
exec python3 tests/fabricated/as3/gen/rebless.py "$@"
