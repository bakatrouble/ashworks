#!/usr/bin/env python3
"""Rewrite parity-worded cast/float lint reasons to invariants.

Tier-3 ast-grep-py transform (evidence in README.md):
selects attribute items naming a cast_* or float_cmp
lint, rewrites only the `reason = "..."` literal via
the reviewed RULES table below (bound/exactness
clauses preserved, Java/FFDec/parity framing dropped),
and asserts no parity word survives. --dry-run prints
the distinct before/after mapping without writing.
"""
import re
import sys
from pathlib import Path

from ast_grep_py import SgRoot

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/ffdec-lib/src"
LINTS = (
    "cast_possible_truncation",
    "cast_possible_wrap",
    "cast_sign_loss",
    "cast_precision_loss",
    "float_cmp",
)
DRY = "--dry-run" in sys.argv

EXACT = {
    "Java source compares doubles exactly (==/!=) at these sites":
        "values at these sites are exact doubles; comparison is by exact value",
    "Java source compares intersection parameters exactly (== 0.0/1.0)":
        "intersection parameters are compared exactly against 0.0/1.0 by design",
    "Java (long)(double)/(int)(double) casts mirror EcmaScript numeric conversion":
        "casts follow EcmaScript numeric conversion (truncate toward zero, saturate)",
    "Java source preserved verbatim in this port":
        "exact comparison by design at these sites",
    "Java domain-memory byte is signed; widening to double matches upstream":
        "domain-memory byte is signed; widening to double is exact for the byte range",
    "Java Math.round casts and exact sentinel comparisons":
        "Math.round casts; sentinel values are compared exactly",
    "Java long bit patterns reinterpreted as signed":
        "long bit patterns are reinterpreted as signed (wrapping)",
    "Java (int)(double) cast saturates the same way in Rust float-to-int casts":
        "float-to-int cast saturates (Rust `as` semantics)",
    "Java (long) cast truncates toward zero by design":
        "cast truncates toward zero by design",
    "Java getResult widens the long to double the same way":
        "long widened to double (lossy above 2^53 by design)",
    "Java long-to-double duration division":
        "long-to-double duration division (lossy above 2^53 by design)",
    "Java (long)(double) narrowing casts saturate the same way in Rust float-to-int casts":
        "float-to-int narrowing casts saturate (Rust `as` semantics)",
    "Java Long->double conversion is lossy the same way":
        "long-to-double conversion is lossy above 2^53 by design",
    "Java (float) cast of the double value truncates the same way":
        "float cast of the double value truncates toward zero",
    "Java (int) value cast truncates like Java":
        "int value cast truncates toward zero",
    "Java (long)(double) EcmaScript.toNumberAs2 truncates the same way":
        "EcmaScript toNumberAs2 conversion truncates toward zero",
    "Java (long)(double) narrowing + mask mirrors EcmaScript.toUint32":
        "narrowing plus mask follows EcmaScript toUint32 (mod 2^32)",
    "Java `(int) dn == dn` exact comparison replicated (EcmaScript.java:595)":
        "`(int) dn == dn` exact comparison (integral-value check)",
    "Java (int)dn == dn check; truncation is the semantics":
        "(int) dn == dn check; truncation is the semantics",
    "NaN-aware Ecma equality (Java == semantics)":
        "NaN-aware Ecma equality (exact == semantics)",
    "Java sameDouble uses == before epsilon (ColorMatrixConvertor)":
        "exact equality before epsilon (ColorMatrixConvertor)",
    "Java Double.equals compares by bit value, mirrored here":
        "Double.equals compares by bit value",
    "Java constant() exact curve equality":
        "constant() exact curve equality by design",
    "Java exact float comparisons for miter/alpha":
        "exact float comparisons for miter/alpha by design",
    "Java exact endpoint checks":
        "exact endpoint checks by design",
    "Java exact channel equality for change detection":
        "exact channel equality for change detection by design",
    "Java Action.toFloatPoint inequality compares exact double values":
        "inequality compares exact double values by design",
    "Java EcmaScript.toString compares (int) cast equality exactly":
        "EcmaScript toString compares (int) cast equality exactly",
    "Java Integer.toHexString renders two's-complement unsigned hex":
        "two's-complement unsigned hex rendering by design",
    "Java Float.hashCode reinterprets the bits as a signed int":
        "float bits reinterpreted as a signed int (hashCode)",
    "Java Double.hashCode folds the 64 bits to the low 32 bits":
        "64 hash bits folded to the low 32 bits",
    "Java hashCode folds 64-bit hashes into int the same way":
        "64-bit hash folded to int (low 32 bits)",
    "Java hashCode narrows long bits to int with wrap":
        "long bits narrowed to int with wrap (low 32 bits)",
    "Java hash codes reinterpret float bits as signed ints":
        "float bits reinterpreted as signed ints (hash codes)",
    "Java int hashCode wraps the 64-bit hash to 32 bits":
        "64-bit hash wrapped to 32 bits",
    "Java Random.nextInt int arithmetic wraps deliberately":
        "int arithmetic wraps deliberately (seed scramble)",
    "Java (char) cast truncation replicated (ch is a UTF-16 unit quotient/remainder)":
        "(char) cast truncates to one UTF-16 unit (quotient/remainder)",
    "Java (char) cast truncates to one UTF-16 unit":
        "(char) cast truncates to one UTF-16 unit",
    "Java int bit assembly; wrapped halves are the format":
        "int bit assembly; wrapped halves are the format",
    "Java branch block arity mirrors the upstream signature; the Java block ports section-by-section; Java intValue truncates":
        "branch block arity is intentional; intValue truncates toward zero",
    "Java double count arithmetic ported as written":
        "double count arithmetic truncates toward zero",
    "DDSReader port keeps Java variable names (c0/c1/a/t) and u32 mask indexing":
        "DDSReader keeps variable names (c0/c1/a/t) and u32 mask indexing",
    "Java (int) casts of the lerped channel doubles mirror the port conversion":
        "(int) casts of the lerped channel doubles truncate toward zero",
}

RULES = [
    (r"^faithful port of the Java [^;]+; ", ""),
    (r"truncates like Java\b", "truncates toward zero"),
    (r"truncates the same way", "truncates toward zero"),
    (r"the same way in Rust float-to-int casts", "(Rust float-to-int `as` semantics)"),
    (r"the same way", "by design"),
    (r"same rounding as Java\b", "same rounding"),
    (r"same rounding", "rounding by design"),
    (r"matches upstream\b", "by design"),
    (r"as upstream\b", "by design"),
    (r"like upstream\b", "by design"),
    (r"lossy as upstream\b", "lossy by design"),
    (r"ported verbatim\b", "intentional"),
    (r"port preserved verbatim in this port", "intentional"),
    (r"in this port\b", ""),
    (r"mirrored here\b", ""),
    (r"mirrors the Java ", ""),
    (r"mirroring the Java ", ""),
    (r"mirror(s)? the Java ", ""),
    (r"Java ", ""),
    (r"java ", ""),
    (r"\bJava\b", ""),
    (r"as written in Java", "by design"),
    (r"as written\b", "by design"),
    (r"Java int (\w+)", r"int \1"),
    (r"Java locals", "local names"),
    (r"Java variable names", "variable names"),
    (r"Java boolean\[\] access", "boolean[]-style access"),
    (r"\(Java int state replicated\)", "(int state)"),
    (r"\(Java == semantics\)", "(exact == semantics)"),
    (r"scale is positive in that branch \(Java int scale replicated\)",
     "scale is positive in that branch"),
    (r"a/b/c mirror the  locals", "a/b/c are the local names"),
    (r"variable names mirror the upstream locals", "variable names are the local names"),
    (r"JavaMap<", "Map<"),
    (r"\bport(ed)? (of|as|in)\b", "intentional"),
    (r"faithful ", ""),
    (r"FFDec ", ""),
    (r"\bparity\b", "equivalence"),
]

PARITY = re.compile(r"java|ffdec|parity|faithful|port", re.I)


def rewrite(reason):
    if reason in EXACT:
        return EXACT[reason]
    out = reason
    for pat, repl in RULES:
        out = re.sub(pat, repl, out)
        out = re.sub(r"  +", " ", out)
    out = out.strip(" ;")
    if out and out[0].isupper() and not (len(out) > 1 and out[1].isupper()):
        out = out[0].lower() + out[1:]
    return out


def process(path):
    text = path.read_text()
    root = SgRoot(text, lang="rust").root()
    edits = []
    mapping = {}

    def visit(node):
        if node.kind() in ("attribute_item", "inner_attribute_item"):
            attr = node.text()
            if any(l in attr for l in LINTS) and "reason" in attr:
                # Find reason string literal by scanning children.
                stack = [node]
                while stack:
                    cur = stack.pop()
                    if cur.kind() == "string_literal":
                        raw = cur.text()
                        if len(raw) >= 2 and raw[0] == '"':
                            inner = raw[1:-1]
                            new = rewrite(inner)
                            if new != inner:
                                mapping[inner] = new
                                if not DRY:
                                    rng = cur.range()
                                    edits.append(
                                        (rng.start.index, rng.end.index, f'"{new}"')
                                    )
                    stack.extend(cur.children())
        for c in node.children():
            visit(c)

    visit(root)
    if not DRY and edits:
        for s, e, r in sorted(edits, reverse=True):
            text = text[:s] + r + text[e:]
        path.write_text(text)
    return mapping


def main():
    allmap = {}
    for path in sorted(SRC.rglob("*.rs")):
        allmap.update(process(path))
    bad = {k: v for k, v in allmap.items() if PARITY.search(v)}
    for old in sorted(allmap):
        print(f"{old!r} -> {allmap[old]!r}")
    print(f"distinct rewritten: {len(allmap)}; still parity-worded: {len(bad)}")
    for old, new in bad.items():
        print(f"UNMATCHED {old!r} -> {new!r}")
    if bad:
        sys.exit(1)


if __name__ == "__main__":
    main()
