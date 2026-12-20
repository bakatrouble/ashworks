#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Round-3 targeted inputs: a valid lint gym (warning-gated LintEvaluator
overloads: while/do/continue/finally/delete/parens/vector/use-namespace/
qualified/include/deprecated/dup-var/bare-func-ref), a doc-comment file for
the remaining emit() helpers, and a valid rich-MXML case for valid-path
JavaCC productions. Appends to the same staging dir. Stdlib only.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import sys
sys.path.insert(0, str(Path(__file__).parent))
from mutate import Gen  # noqa: E402
from mutate2 import build2  # noqa: E402

GYM = """package {
import flash.utils.getTimer;
public class CLASS {
    public namespace NS1;
    NS1 var nsv:String = "q";
    private var vec:Vector.<int> = new <int>[1, 2, 3];
    private var doc:XML = <r><i id="1">t</i><e/></r>;
    [Deprecated(message="old", replacement="go")]
    public function old():String { return "o"; }
    public function CLASS() { super(); }
    public function go(n:int, ...rest):String {
        var s:String = "v";
        var dup:int = 1;
        var dup:int = dup + 1;
        go;
        var dyn:Object = {};
        delete dyn.x;
        var p:* = (s);
        var pl:* = (1, 2);
        var q:* = (((1)));
        var ee:XML = <r/>;
        var w:int = 0;
        while (w < 3) { w++; if (w == 2) { continue; } }
        do { w--; } while (w > 0);
        for each (var r in rest) { s += r; }
        try { throw new Error("x"); } catch (e:Error) { s += e.message; } finally { s += "!"; }
        var f:XMLList = doc..i.(@id == "1");
        var g:* = doc.*;
        default xml namespace = new Namespace("http://x/y");
        var h:QName = new QName("a");
        var qi:* = NS1::nsv;
        with (this) { s += "w"; }
        label1: for (var i:int = 0; i < 2; i++) { if (i) { continue label1; } break; }
        ;
        var box:Object = 5;
        var u:* = -n;
        var v:* = n++;
        var t:* = (n > 0) ? "y" : "n";
        var bin:* = (n + 1) * (n - 1) / 2 % 3;
        var cmp:* = (n === 1) && (n !== 2) || !(n < 0);
        var bits:* = (n << 1) | (n >> 1) | (n >>> 1) ^ n;
        var inst:* = (this is CLASS);
        var coer:* = n as int;
        var sup:* = super.toString();
        var re:RegExp = /ab+c/gi;
        var tm:Number = getTimer();
        s += ("lit").length + [1,2][0] + {a:1}.a;
        old();
        include "frag.as";
        use namespace NS1;
        s += nsv;
        return s + dup + p + pl + q + ee + w + f + g + h + qi + u + v + t + bin + cmp + bits + inst + coer + sup + vec + re.source + tm + box;
    }
}
}
"""

DOC_VECTOR = """package {
/** Vector docs: {@link Vector.<String>} and {@link flash.utils.Dictionary}.
 *  Escapes: &amp; &lt; &gt; in text, plus <b>bold</b>.
 *  Indexed: Vector.<int> of size 3, see {@link Vector}.
 *  @param v a vector of ints
 *  @return joined string
 *  @see Vector
 */
public class CLASS {
    /** Join.
     *  @param v input
     *  @return out
     */
    public function join(v:Vector.<int>):String { return v.join(","); }
}
}
"""

MXML_RICH = """<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx" currentState="a">
<fx:Metadata>[Event(name="go", type="flash.events.Event")]</fx:Metadata>
<fx:Script><![CDATA[
import mx.controls.Alert;
[Bindable]
public var title:String = "hi";
public function run():String { return title; }
]]></fx:Script>
<fx:Declarations><fx:String id="who">world</fx:String><fx:XML id="xd"><r><i>t</i></r></fx:XML></fx:Declarations>
<fx:Binding source="who" destination="title"/>
<s:states><s:State name="a"/><s:State name="b"/></s:states>
<s:transitions><s:Transition fromState="a" toState="b"><s:Fade duration="200"/></s:Transition></s:transitions>
<s:VGroup><s:Button id="b" label="{title}" click="run()" includeIn="a"/><s:Label text="{title} {who}" excludeFrom="b"/></s:VGroup>
<fx:Style>.a { color: #ff0000; }</fx:Style>
</s:Application>
"""


def build3(stage: Path) -> int:
    g = Gen(stage)
    before = g.n
    gym = GYM.replace("CLASS", "MuLintGym")
    g.emit("mu-lint-gym", {"MuLintGym.as": gym.encode(),
                           "frag.as": b's += "-inc";\n'},
           "MuLintGym.as", "lint gym: warning-gated node overloads", "lint-gym")
    gym_nowarn = GYM.replace("CLASS", "MuLintGymNoWarn")
    g.emit("mu-lint-gym-nowarn", {"MuLintGymNoWarn.as": gym_nowarn.encode(),
                                  "frag.as": b's += "-inc";\n'},
           "MuLintGymNoWarn.as", "lint gym, warnings off: warnMap-off path",
           "lint-gym", ["-show-actionscript-warnings=false"])
    g.text_as("mu-doc-vector", DOC_VECTOR.replace("CLASS", "MuDocVector"),
              "doc emit helpers: indexed types, escapes", "doc-vector",
              ["-compiler.doc=true"])
    g.mxml("mu-mxml-rich", MXML_RICH.encode(),
           "valid rich MXML: states/transitions/metadata/binding/style",
           "mxml-rich")
    print(f"round3 added {g.n - before} candidates")
    return g.n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stage", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "mut-stage"))
    args = ap.parse_args()
    stage = Path(args.stage)
    from mutate import build  # noqa: E402
    build(stage)
    build2(stage)
    build3(stage)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())