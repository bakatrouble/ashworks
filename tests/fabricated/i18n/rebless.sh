#!/usr/bin/env bash
# Regenerate expected fingerprints for fabricated i18n cases from the
# reference binary SDK (never ant-built). Usage:
#   tests/fabricated/i18n/rebless.sh             # re-bless all cases
#   tests/fabricated/i18n/rebless.sh --check     # verify, do not write
#   tests/fabricated/i18n/rebless.sh --ids a,b   # only these cases
# Env: FLEX_HOME (default /home/user/Applications/apache-flex-sdk-4.16.1-bin).
set -u
cd "$(dirname "$0")/../../.."
exec python3 tests/fabricated/i18n/gen/rebless.py "$@"
