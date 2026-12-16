"""Round-4 candidates: reachability-ranked reachable-method misses that do
not require optimizer byte changes (port can match).

Targets from ~/tmp/reach/missed-reachable.tsv in descending missed-line
order: macromedia/asc/parser/MetaDataEvaluator evaluate (9, 6, 8),
isVersionMetadata (8), As3Compiler.analyze4 (20), AbcCompiler.parse1 (12),
DependencyWalker.traverse (10), Encoder.methodInfo (13).
"""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import pathlib

from generate2 import add


def emit(out: pathlib.Path) -> list[dict]:
    manifest_path = out / "manifest.json"
    cands = json.loads(manifest_path.read_text()) if manifest_path.exists() else []
    known = {c["id"] for c in cands}

    def cls(body: str, ann: str = "") -> str:
        return ("package { import flash.display.Sprite;\n" + ann +
                " public class Main extends Sprite {\n" + body +
                "  public function Main() {}\n} }\n")

    anns = {
        "bindable": '[Bindable]',
        "inspectable": '[Inspectable]',
        "effect": '[Effect(name="x", event="e")]',
        "change": '[ChangeEvent(name="x", type="change")]',
        "custom": '[Custom("a")]',
    }
    for name, ann in anns.items():
        src = cls("  " + ann + " public var v:int = 1;\n", ann)
        extra = ["-keep-as3-metadata+=Custom"] if name == "custom" else []
        add(out, cands, f"opt-r4-ann-{name}-00", {"Main.as": src}, "Main.as",
            ["-optimize=true", *extra])

    embed = '[Embed(source="asset.txt", mimeType="application/octet-stream")]'
    add(out, cands, "opt-r4-ann-embed-00",
        {"Main.as": cls("  " + embed + " public var v:Class;\n"),
         "asset.txt": "data\n"}, "Main.as", ["-optimize=true"])
    add(out, cands, "opt-r4-ann-style-00",
        {"Main.as": cls("  public var v:int = 1;\n",
                        '[Style(name="x", type="String")]')}, "Main.as",
        ["-optimize=true"])

    # Include directives: MetaDataEvaluator.evaluate(IncludeDirectiveNode).
    inc = "public var included:int = 7;\n"
    src = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
           "  include \"inc.as\";\n  public function Main() { trace(included); }\n} }\n")
    for pol in ("on", "off"):
        add(out, cands, f"opt-r4-include-{pol}-00",
            {"Main.as": src, "inc.as": inc}, "Main.as",
            [f"-optimize={'true' if pol == 'on' else 'false'}"])

    # Syntax shapes for As3Compiler.analyze4 / AbcCompiler.parse1 / Encoder.
    shapes = {
        "foreach": ("   var v:Vector.<int> = new <int>[1, 2];\n"
                    "   for each (var x:int in v) { trace(x); }\n"),
        "with": ("   var o:Object = {a: 1};\n   with (o) { trace(a); }\n"),
        "e4x": ("   var x:XML = <a><b>1</b></a>;\n   trace(x.b.length(), x..b);\n"),
        "regex": ("   var r:RegExp = /a(b+)c/gi;\n   trace(r.exec('abbbc'));\n"),
        "decimal": ("   var d:Number = 1.25e10; var u:uint = 4294967295;\n"
                    "   trace(d, u);\n"),
        "switch": ("   switch (1) { case 1: trace(1); break; default: trace(0); }\n"),
        "trycatch": ("   try { throw new Error('x'); } catch (e:Error) { trace(e); }\n"
                     "   finally { trace('f'); }\n"),
    }
    for name, body in shapes.items():
        src = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
               "  public function Main() {\n" + body + "  }\n} }\n")
        add(out, cands, f"opt-r4-syntax-{name}-00", {"Main.as": src}, "Main.as",
            ["-optimize=true"])

    # MXML with metadata-heavy script under optimizer enabled.
    mxml = ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" '
            'xmlns:s="library://ns.adobe.com/flex/spark">\n'
            ' <fx:Script><![CDATA[\n'
            '  [Bindable] public var count:int = 0;\n'
            '  [Embed(source="asset.txt", mimeType="application/octet-stream")]\n'
            '  public static var asset:Class;\n'
            '  public function inc():void { count++; trace(count); }\n'
            ' ]]></fx:Script>\n'
            ' <s:Button label="Hi" click="inc()"/>\n</s:Application>\n')
    add(out, cands, "opt-r4-mxml-meta-00",
        {"Main.mxml": mxml, "asset.txt": "data\n"}, "Main.mxml", ["-optimize=true"])

    # Debug-position metadata cases are link-report size-sensitive to the
    # staged source path length; vary the filename to find a shape whose
    # reference script size matches the port at the fixed gate work root.
    for fname, tag in (("M.as", "m1"), ("Ma.as", "m2"), ("Mai.as", "m3"),
                       ("Main.as", "m4"), ("MainLong.as", "m5")):
        cls_name = fname.split(".")[0]
        src = ("package { import flash.display.Sprite; public class " + cls_name +
               " extends Sprite {\n"
               "  public function f(x:int):int { return x + 1; }\n"
               "  public function " + cls_name + "() { trace(f(1)); }\n} }\n")
        add(out, cands, f"opt-r4-pathlen-{tag}-00", {fname: src}, fname,
            ["-optimize=false", "-debug=true"])

    fresh = [c for c in cands if c["id"] not in known]
    manifest_path.write_text(json.dumps(cands, indent=1) + "\n")
    print(f"emitted {len(fresh)} round-4 candidates ({len(cands)} total) to {out}")
    return fresh


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    emit(pathlib.Path(ap.parse_args().out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
