#!/bin/sh
# Package the release binaries for one target into dist/.
# Usage: scripts/package-release.sh <target-triple> <version>
# Expects binaries in target/<triple>/release/. The classic compilers are
# built as *-cli and renamed to their user-facing names in the archive.
set -eu

cd "$(dirname "$0")/.."
target="$1"
version="$2"
name="ashworks-${version}-${target}"
src="target/${target}/release"
ext=""
case "$target" in *windows*) ext=".exe" ;; esac

rm -rf "dist/${name}"
mkdir -p "dist/${name}"

# Cargo binary name -> shipped name.
while read -r from to; do
  cp "${src}/${from}${ext}" "dist/${name}/${to}${ext}"
done <<EOF
mxmlc-cli mxmlc
compc-cli compc
amxmlc-cli amxmlc
acompc-cli acompc
asc asc
asdoc asdoc
copylocale copylocale
fdb fdb
flex flex
ffdec ffdec
swf-inspect swf-inspect
swc-inspect swc-inspect
abc-verify abc-verify
abc-transplant abc-transplant
flex-lsp flex-lsp
EOF

cp README.md LICENSE NOTICE "dist/${name}/"

cd dist
case "$target" in
  *windows*) 7z a -bso0 "${name}.zip" "${name}" ;;
  *) tar czf "${name}.tar.gz" "${name}" ;;
esac
rm -rf "${name}"
ls -l
