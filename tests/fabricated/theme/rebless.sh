#!/usr/bin/env bash
# Regenerate expected fingerprints for fabricated theme cases from the
# reference binary SDK (never ant-built). Usage:
#   tests/fabricated/theme/rebless.sh             # re-bless all cases
#   tests/fabricated/theme/rebless.sh --check     # verify, do not write
#   tests/fabricated/theme/rebless.sh --ids a,b   # only these cases
# Env: FLEX_HOME (default /home/user/Applications/apache-flex-sdk-4.16.1-bin).
set -u
cd "$(dirname "$0")/../../.."
exec python3 tests/fabricated/theme/gen/rebless.py "$@"
