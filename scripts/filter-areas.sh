#!/bin/bash
# usage: scripts/filter-areas.sh <worktree>
#
# Prints the fabricated-corpus area filter appropriate for the diff
# between merge-base(HEAD, master) and HEAD in <worktree>, or FULL when
# the full suite must run. Leaf crates map to the areas that exercise
# them; any core crate (emitter, frontend, compiler-core, linker,
# mxml/as3 generation, the CLIs, the harness itself) or any unmapped
# crate forces FULL — a conservative fallback, since a core change can
# flip cases in every area. Areas print in canonical AREAS order
# (as3 cli-config css-media link-swc mutation mxml i18n theme optimizer), comma-joined.
set -u
cd "$1" || exit 1
BASE="$(git merge-base HEAD master 2>/dev/null)" || { echo FULL; exit 0; }
if [ "$BASE" = "$(git rev-parse HEAD)" ]; then echo FULL; exit 0; fi
CHANGED="$(git diff --name-only "$BASE"..HEAD -- crates/ | sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u)"
if [ -z "$CHANGED" ]; then echo FULL; exit 0; fi

AREAS=""
add() { case " $AREAS " in *" $1 "*) ;; *) AREAS="$AREAS $1" ;; esac; }
for crate in $CHANGED; do
    case "$crate" in
        flex-swc)          add as3; add cli-config; add link-swc; add mxml ;;
        flex-css)          add cli-config; add css-media; add mxml ;;
        flex-media)        add as3; add cli-config; add css-media; add link-swc; add mxml ;;
        flex-localization) add cli-config; add link-swc; add mxml; add i18n ;;
        flex-oem)          add as3; add cli-config; add mxml ;;
        flex-xfl)          add cli-config; add link-swc; add mxml ;;
        *) echo FULL; exit 0 ;;
    esac
done

OUT=""
for a in as3 cli-config css-media link-swc mutation mxml i18n theme optimizer; do
    case " $AREAS " in *" $a "*)
        if [ -z "$OUT" ]; then OUT="$a"; else OUT="$OUT,$a"; fi ;;
    esac
done
echo "${OUT:-FULL}"
