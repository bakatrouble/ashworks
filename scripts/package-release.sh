#!/bin/sh
# Package the release binaries for one target into dist/.
# Usage: scripts/package-release.sh <target-triple> <version>
# Expects binaries in target/<triple>/release/. The eight legacy
# tools ship as the one ashworks-compat multicall binary; the
# archive carries a link named after each classic tool pointing
# at it (symlinks in tar archives, copies in Windows zips).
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

# Multicall binary + one classic-name link per legacy tool.
cp "${src}/ashworks-compat${ext}" "dist/${name}/ashworks-compat${ext}"
for tool in mxmlc compc amxmlc acompc asc asdoc copylocale fdb; do
  if [ -n "$ext" ]; then
    cp "${src}/ashworks-compat${ext}" "dist/${name}/${tool}${ext}"
  else
    ln -s "ashworks-compat" "dist/${name}/${tool}"
  fi
done

# Modern tools ship under their own names. `ashworks` hosts the
# inspect/verify/fmt/lint/digest/font/deps subcommands (no separate
# binaries for those tools); `ash-decompiler` and `ash-transplant`
# are separate LGPL binaries.
for tool in ashworks ash-decompiler ash-transplant ashworks-lsp; do
  cp "${src}/${tool}${ext}" "dist/${name}/${tool}${ext}"
done

cp README.md LICENSE NOTICE "dist/${name}/"

cd dist
case "$target" in
  *windows*) 7z a -bso0 "${name}.zip" "${name}" ;;
  *) tar czf "${name}.tar.gz" "${name}" ;;
esac
rm -rf "${name}"
ls -l
