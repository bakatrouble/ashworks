#!/bin/sh
# Build the mdBook user documentation in book/.
# Usage: scripts/book.sh [build|test|serve|clean]
# mdBook 0.5 syntax: `mdbook build [dir]`, `mdbook test [dir]`.
set -eu

cd "$(dirname "$0")/.."
cmd="${1:-build}"

case "$cmd" in
  build)
    mdbook build book
    # Rust code blocks are not used for tool examples (they are shell/AS3/
    # MXML/TOML), but run the test pass when available on 0.5.x: it is a
    # no-op for books without ```rust blocks and catches broken rust fences.
    mdbook test book
    ;;
  test)
    mdbook test book
    ;;
  serve)
    mdbook serve book
    ;;
  clean)
    mdbook clean book
    ;;
  *)
    echo "usage: $0 [build|test|serve|clean]" >&2
    exit 2
    ;;
esac
