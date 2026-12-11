#!/usr/bin/env bash
# Dev-loop validation for abc-transplant (see docs/workflow/abc-transplant.md).
#
# Two-step flow, end to end with real artifacts:
#   1. Compile a small AS3 app with this workspace's release mxmlc-cli.
#   2. Change one class (Greeter), recompile, and transplant the fresh
#      class SWF into the app with the release abc-transplant binary.
# Then check with swf-inspect diff (expect: first divergence at the
# frame1 DoABC2 tag) and with abc-dump (expect: the v2 string present).
#
# Requires FLEX_HOME (the Apache Flex SDK root, for flex-config.xml /
# playerglobal). Set KEEP_WORK=1 to keep the temp workdir for inspection.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)

if [ -z "${FLEX_HOME:-}" ]; then
    echo "error: FLEX_HOME is unset (point it at the Apache Flex SDK root)" >&2
    exit 2
fi

cd "$ROOT"
cargo build --release -p mxmlc-cli -p abc-transplant -p swf-inspect
cargo build --release -p abc-transplant --example abc-dump

MXMLC="$ROOT/target/release/mxmlc-cli"
TRANSPLANT="$ROOT/target/release/abc-transplant"
INSPECT="$ROOT/target/release/swf-inspect"
DUMP="$ROOT/target/release/examples/abc-dump"

WORK=$(mktemp -d "${TMPDIR:-/tmp}/abc-transplant-devloop.XXXXXX")
if [ "${KEEP_WORK:-0}" != "1" ]; then
    trap 'rm -rf "$WORK"' EXIT
fi
mkdir -p "$WORK/src"

# Greeter is an internal class in the entry file so the compiled SWF
# always defines it (external user classes are reference-only in our
# compiler's current output; see docs/workflow/abc-transplant.md).
printf '%s\n' \
    'package {' \
    '  import flash.display.Sprite;' \
    '  public class Main extends Sprite {' \
    '    public function Main() { this.name = Greeter.message(); }' \
    '  }' \
    '}' \
    'class Greeter {' \
    '  public static function message():String { return "hello v1"; }' \
    '}' \
    > "$WORK/src/Main.as"

echo "== compile app v1 with release mxmlc-cli"
env FLEX_HOME="$FLEX_HOME" "$MXMLC" -source-path "$WORK/src" -output "$WORK/app.swf" "$WORK/src/Main.as"

sed -i 's/hello v1/hello v2 gloriously longer/' "$WORK/src/Main.as"
echo "== compile fresh v2 (Greeter changed)"
env FLEX_HOME="$FLEX_HOME" "$MXMLC" -source-path "$WORK/src" -output "$WORK/fresh.swf" "$WORK/src/Main.as"

echo "== transplant Greeter into app (main tag frame1)"
"$TRANSPLANT" --app "$WORK/app.swf" --main frame1 --replace "$WORK/fresh.swf:Greeter" -o "$WORK/patched.swf"

echo "== swf-inspect diff (exit 1 = different, expected at frame1)"
if "$INSPECT" diff "$WORK/app.swf" "$WORK/patched.swf" > "$WORK/diff.txt" 2>&1; then
    echo "error: swf-inspect reports app and patched identical" >&2
    exit 1
fi
head -n 20 "$WORK/diff.txt"

echo "== abc-dump patched frame1 (expect the v2 string)"
"$DUMP" "$WORK/patched.swf" --tag frame1 > "$WORK/patched.dump"
grep -q 'hello v2 gloriously longer' "$WORK/patched.dump"
head -n 1 "$WORK/patched.dump"

ls -l "$WORK/app.swf" "$WORK/fresh.swf" "$WORK/patched.swf"
echo "OK dev-loop validation passed (workdir: $WORK)"
