"""Round-6 valid AS3 cases: scale and expression-depth probes (stdlib only)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from valid3 import POOL, PRELUDE  # noqa: E402


def v_monster(rng):
    idx = list(range(len(POOL)))
    for i in range(len(idx) - 1, 0, -1):
        j = rng.randrange(i + 1)
        idx[i], idx[j] = idx[j], idx[i]
    stmts = "\n".join(POOL[k] for k in idx[:95])
    return (PRELUDE + stmts + "\ntrace(a + b + s + n);", {})


def v_exprchain(rng):
    n = rng.randrange(5) + 2
    chain = " + ".join(["a"] * (40 + n * 10))
    cond = "a > 0"
    for _ in range(6):
        cond = "(%s ? a : b)" % cond
    body = (
        "var a:int = 3;\nvar b:Number = 1.5;\n"
        "var big:int = %s;\n"
        "var s2:String = %s;\n"
        "var v2:int = %s;\n"
        "trace(big + s2.length + v2);" % (
            chain,
            " + ".join(['"s%d"' % i for i in range(30)]),
            cond)
    )
    return (body, {})


def v_xmldeep(rng):
    n = rng.randrange(50)
    ops = [
        'var x:XML = <a><b id="1">t1</b><b id="2">t2</b></a>;',
        "x.a%d = %d;" % (n, n),
        "trace(x.a%d);" % n,
        "delete x.b[0];",
        "x.appendChild(<n%d>%d</n%d>);" % (n, n, n),
        "trace(x..*.length());",
        "var f%d:XMLList = x.b.(text() == \"t1\");" % n,
        "trace(f%d.length());" % n,
        "x.prependChild(<z>0</z>);",
        "trace(x.children().length() + x.attributes().length());",
        "x.normalize();",
        "trace(x.toXMLString().length());",
    ]
    return ("\n".join(ops) + "\ntrace(x);", {})


BUILDERS = [
    "monster", "exprchain", "xmldeep",
]

FN = {
    "monster": v_monster, "exprchain": v_exprchain, "xmldeep": v_xmldeep,
}
