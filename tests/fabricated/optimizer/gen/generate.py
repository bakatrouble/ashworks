"""Emit deterministic candidates exercising mxmlc's optimizer-enabled path.

The Java `adobe.abc.GlobalOptimizer` is NOT reachable from `bin/mxmlc`
(scope.csv: out-of-scope, only asc embedding.Compiler referencer).
The reachable optimizer path is `-optimize` -> `Mxmlc` PostLink ->
`macromedia.abc.Optimizer` via `DependencyWalker`, plus the ASC
metadata/bytecode decisions gated by `!optimize()` in `As3Compiler`.
Candidates vary the flag spelling/polarity and program shapes that
change optimizer/metadata/codegen decisions: loops, try/catch,
dynamic property access, inheritance/interfaces, embedded assets,
resource bundles, frames, externs and metadata.
"""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import pathlib


def as_main(body: str = "", cls: str = "Main") -> str:
    return (
        "package {\n import flash.display.Sprite;\n"
        f" public class {cls} extends Sprite {{\n"
        "  public function " + cls + "() {\n" + body + "\n  }\n }\n}\n"
    )


MXML_HEAD = '''<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
'''
MXML_BODY = ''' <fx:Script><![CDATA[
   public function calc(a:int):int { var s:int = 0; for (var i:int = 0; i < a; i++) { s += i; } return s; }
 ]]></fx:Script>
 <s:Button id="b" label="Hi" click="calc(3)"/>
</s:Application>
'''

FLAGS = {
    "default": [],
    "true": ["-optimize=true"],
    "false": ["-optimize=false"],
    "dotted-true": ["-compiler.optimize=true"],
    "dotted-false": ["-compiler.optimize=false"],
    "debug-true": ["-optimize=true", "-debug=true"],
    "debug-false": ["-optimize=false", "-debug=true"],
}

BODIES = {
    "arith": "   var a:int = 1 + 2 * 3; trace(a);",
    "loop": "   var s:int = 0; for (var i:int = 0; i < 10; i++) { s += i; } trace(s);",
    "trycatch": "   try { throw new Error('x'); } catch (e:Error) { trace(e.message); } finally { trace('f'); }",
    "dynamic": "   var o:Object = {}; o['k'] = 1; trace(o.k);",
    "strings": "   var s:String = 'abc'; s += 'def'; trace(s.length);",
    "inline": "   var f:Function = function(x:int):int { return x + 1; }; trace(f(2));",
}


def emit(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []

    def add(cid, files, main, argv):
        d = out / cid
        d.mkdir(parents=True, exist_ok=True)
        for rel, val in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(val if isinstance(val, bytes) else val.encode())
        cands.append({"id": cid, "main": main, "argv": list(argv)})

    # Flag matrix over the same tiny AS program.
    for name, flags in FLAGS.items():
        add(f"opt-v-flag-{name}-00", {"Main.as": as_main(BODIES["arith"])}, "Main.as", flags)

    # Program shapes under optimize=true (the default enabled path).
    for name, body in BODIES.items():
        add(f"opt-v-shape-{name}-00", {"Main.as": as_main(body)}, "Main.as", ["-optimize=true"])

    # MXML with Script/state-style code under both polarities.
    for name, flags in FLAGS.items():
        add(f"opt-v-mxml-{name}-00", {"Main.mxml": MXML_HEAD + MXML_BODY}, "Main.mxml", flags)

    # Metadata-heavy AS (MetaDataEvaluator / ConfigVar paths).
    meta = '''package {
 import flash.display.Sprite;
 [Bindable]
 [Embed(source="asset.txt", mimeType="application/octet-stream")]
 public class Main extends Sprite {
  [Embed(source="asset.txt", mimeType="application/octet-stream")]
  public static var asset:Class;
  public function Main() { trace(asset); }
 }
}
'''
    for name, flags in (("on", ["-optimize=true"]), ("off", ["-optimize=false"])):
        add(f"opt-v-meta-{name}-00", {"Main.as": meta, "asset.txt": "data\n"}, "Main.as", flags)

    # Inheritance/interfaces + externs + frames (link/PostLink shapes).
    lib = '''package { public interface IFace { function run():int; } }
'''
    base = '''package { public class Base implements IFace { public function run():int { return 1; } } }
'''
    derived = '''package {
 public class Main extends Base {
  public function Main() { trace(run()); }
  override public function run():int { return super.run() + 1; }
 }
}
'''
    for name, extra in (
        ("plain", []),
        ("extern", ["-externs=IFace"]),
        ("frame", ["-frames.frame=extra,Base"]),
        ("include", ["-includes=Base"]),
    ):
        files = {"Main.as": derived, "IFace.as": lib, "Base.as": base}
        add(f"opt-v-link-{name}-00", files, "Main.as", ["-optimize=true", *extra])

    # Resource-bundle + embed combination (PostLink resource paths).
    rb = '''<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
 <fx:Script><![CDATA[
  [ResourceBundle("RB")]
  public var rb:Object = null;
 ]]></fx:Script>
 <s:Label text="Hi"/>
</s:Application>
'''
    add("opt-v-bundle-00", {"Main.mxml": rb, "locale/en_US/RB.properties": "k=v\n"},
        "Main.mxml", ["-locale=en_US", "-source-path=locale/{locale}", "-optimize=true"])

    (out / "manifest.json").write_text(json.dumps(cands, indent=1) + "\n")
    print(f"emitted {len(cands)} candidates to {out}")
    return cands


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    emit(pathlib.Path(ap.parse_args().out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
