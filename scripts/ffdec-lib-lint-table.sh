#!/bin/sh
# Per-lint #[allow]/#[expect] census for crates/ffdec-lib/src,
# measured with ast-grep + jq (the FLEX-399 baseline method:
# multi-line safe, one attribute per record). Prints measured
# counts beside the shrink-only ceilings in
# crates/ffdec-lib/tests/lint_allowlist.txt and the justified
# cast/float keeps in tests/lint_justified_keep.txt, so each
# commit can report the delta. The syn scan test
# (crates/ffdec-lib/tests/unit/lint_scan_test.rs) is the gate;
# this script is the human-readable cross-check.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
SRC="$ROOT/crates/ffdec-lib/src"
CEIL="$ROOT/crates/ffdec-lib/tests/lint_allowlist.txt"
JUST="$ROOT/crates/ffdec-lib/tests/lint_justified_keep.txt"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

for kind in allow expect; do
    ast-grep run -l rust -p "#[$kind(\$\$\$A)]" --json=stream "$SRC" >>"$TMP/attrs.jsonl" 2>/dev/null || true
    ast-grep run -l rust -p "#![$kind(\$\$\$A)]" --json=stream "$SRC" >>"$TMP/attrs.jsonl" 2>/dev/null || true
done

jq -s -r '[.[] | .text | gsub("\n"; " ")] | .[]' "$TMP/attrs.jsonl" >"$TMP/attrs.txt"

TOTAL=$(wc -l <"$TMP/attrs.txt" | tr -d ' ')
PARITY=$(grep -ciE 'reason *= *"[^"]*(java|ffdec|parity|port|faithful)' "$TMP/attrs.txt" || true)

# Per-lint measured counts: lint names between the attribute's
# opening paren and its `, reason` tail, one per line.
awk '{
    i = index($0, "("); rest = substr($0, i + 1)
    if (match(rest, /, *reason/)) rest = substr(rest, 1, RSTART - 1)
    gsub(/\)/, "", rest)
    n = split(rest, a, ",")
    for (k = 1; k <= n; k++) { gsub(/ /, "", a[k]); if (a[k] != "") print a[k] }
}' "$TMP/attrs.txt" | sort | uniq -c | sort -rn >"$TMP/measured.txt"

echo "ffdec-lib/src lint attributes (measured via ast-grep+jq)"
echo "lint measured ceiling delta"
awk '
    FNR == NR {
        if ($0 ~ /^lint\|/) { split($0, p, "|"); ceil[p[2]] = p[3] }
        else if ($0 ~ /^parity\|/) { split($0, p, "|"); parity_ceil = p[3] }
        else if ($0 ~ /^total\|/) { split($0, p, "|"); total_ceil = p[3] }
        next
    }
    {
        lint = $2; count = $1; c = (lint in ceil) ? ceil[lint] : "-"
        seen[lint] = 1
        delta = (c == "-") ? "-" : count - c
        printf "%s %s %s %s\n", lint, count, c, delta
    }
    END {
        for (lint in ceil) if (!(lint in seen)) printf "%s %s %s %s\n", lint, 0, ceil[lint], -ceil[lint]
        printf "PARITY(parity-worded reasons) %s %s %s\n", parity_now, parity_ceil, parity_now - parity_ceil
        printf "TOTAL %s %s %s\n", total_now, total_ceil, total_now - total_ceil
    }
' parity_now="$PARITY" total_now="$TOTAL" "$CEIL" "$TMP/measured.txt"

echo "justified-keep (cast/float) totals from lint_justified_keep.txt:"
awk -F'|' '$1 !~ /^#/ && NF >= 3 { s[$1] += $3 } END { for (k in s) printf "%s %s\n", k, s[k] }' "$JUST" | sort -k2 -rn
