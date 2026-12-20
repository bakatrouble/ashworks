#!/usr/bin/env bash
# Regenerate the checked-in ABC fixtures for the abctools
# coverage script.
#
# asc.jar needs an .abc import providing the builtin definitions (Object, int,
# ...). The stock SDK ships playerglobal.swc, not playerglobal.abc, so this
# script takes PLAYERGLOBAL_ABC from the environment; the copy under the swfasm
# crate's vendor/asc directory is a known-good AVM2 playerglobal.abc.
#
# Usage (from any directory):
#   env FLEX_HOME=/path/to/apache-flex-sdk-4.16.1-bin \
#       PLAYERGLOBAL_ABC=/path/to/playerglobal.abc \
#       bash tests/coverage/cases/abctools/gen_abcs.sh
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
FLEX_HOME="${FLEX_HOME:-/home/user/Applications/apache-flex-sdk-4.16.1-bin}"
PLAYERGLOBAL_ABC="${PLAYERGLOBAL_ABC:-/home/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/swfasm-0.3.0/vendor/asc/playerglobal.abc}"
ASC="$FLEX_HOME/lib/asc.jar"

[ -f "$ASC" ] || { echo "no asc.jar at $ASC" >&2; exit 2; }
[ -f "$PLAYERGLOBAL_ABC" ] || { echo "no playerglobal.abc at $PLAYERGLOBAL_ABC (set PLAYERGLOBAL_ABC)" >&2; exit 2; }

for name in Probe Rich1 Rich2; do
  rm -f "$HERE/$name.abc"
  (cd "$HERE" && java -jar "$ASC" -AS3 -d -md -import "$PLAYERGLOBAL_ABC" "$name.as")
  [ -f "$HERE/$name.abc" ] || { echo "asc did not emit $name.abc" >&2; exit 1; }
  echo "$name.abc $(wc -c < "$HERE/$name.abc") bytes"
done
