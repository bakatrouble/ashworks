"""Round-3 candidates: reachability-targeted reachable-method misses.

Targets, in descending missed-line order from ~/tmp/reach/missed-reachable.tsv:
PostLink.merge(List<byte[]>,ZZ) (56), PostLink.merge(List<DoABC>,ZZ,String)
(54), macromedia.abc.Optimizer.optimize (37), ConstantPool.get* (~150),
Decoder$Opcodes.decode (168), As3Compiler.analyze4 (20),
DependencyWalker.traverse (10), AbcCompiler.parse1 (12).
Variants use tiny/minimal ABCs (so Java's optimizer is byte-neutral and the
port can still match) and a projector output-extension override (so the
console merge path is exercised without a Raw-tag size comparison).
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
    proj = b"MZ\x00\x00stub-projector\n"

    empty = "package { public class Main {} }\n"
    tiny = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
            "  public function Main() {}\n} }\n")
    ops = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
           "  public function Main() {\n"
           "    var a:int = 1; var b:uint = 2; var c:Number = 3.5;\n"
           "    var d:String = 's'; var e:Boolean = true; var f:Object = {};\n"
           "    a += b; c -= 1; a++; --a; trace(a, b, c, d, e, f);\n"
           "  }\n} }\n")
    constants = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
                 "  private const I:int = 2147483647; private const U:uint = 4294967295;\n"
                 "  private const D:Number = 1.25; private const S:String = 'abc';\n"
                 "  private const R:RegExp = /a+b/gi; private const X:XML = <a b='c'/>;\n"
                 "  public function Main() { trace(I, U, D, S, R, X); }\n} }\n")

    # Projector console-merge path with non-SWF output name: no Raw tag to compare.
    for name, src, extra in (
        ("empty", empty, []),
        ("tiny", tiny, []),
        ("ops", ops, []),
        ("tiny-noopt", tiny, ["-optimize=false"]),
    ):
        # Bare: supply our own -output/-link-report so the area's injector
        # does not add a second -output (reference rejects duplicates).
        add(out, cands, f"opt-r3-projexe-{name}-00",
            {"Main.as": src, "avmplus.exe": proj}, "",
            ["-link-report=link-report.xml", "-output=output.exe",
             "-projector=avmplus.exe", "-optimize=true", *extra, "Main.as"])

    # Empty projector: output starts with CWS, so ABC/tag comparison works
    # (a non-empty stub makes the output a Raw tag and trips a size compare).
    for name, src in (("empty", empty), ("tiny", tiny), ("ops", ops)):
        add(out, cands, f"opt-r3-projempty-{name}-00",
            {"Main.as": src, "avmplus.exe": b""}, "Main.as",
            ["-projector=avmplus.exe", "-optimize=true"])

    # Byte-neutral optimizer-enabled programs: run PostLink/Optimizer/Decoder
    # without changing the emitted ABC relative to the port.
    for name, src in (("empty", empty), ("tiny", tiny), ("ops", ops),
                      ("const", constants)):
        add(out, cands, f"opt-r3-min-{name}-00", {"Main.as": src}, "Main.as",
            ["-optimize=true"])

    # Optimizer-driven MXML empty/edge shapes.
    mxml_empty = ('<?xml version="1.0" encoding="utf-8"?>\n'
                  '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" '
                  'xmlns:s="library://ns.adobe.com/flex/spark"/>\n')
    mxml_op = ('<?xml version="1.0" encoding="utf-8"?>\n'
               '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" '
               'xmlns:s="library://ns.adobe.com/flex/spark">\n'
               ' <fx:Script><![CDATA[public var i:int = 1; public var u:uint = 2; '
               'public var d:Number = 3.25;]]></fx:Script>\n'
               ' <s:Label text="x"/>\n</s:Application>\n')
    for name, src in (("empty", mxml_empty), ("op", mxml_op)):
        add(out, cands, f"opt-r3-mxml-{name}-00", {"Main.mxml": src}, "Main.mxml",
            ["-optimize=true"])

    # Linker shapes: includes/externs/frames/RSL-ish bundles under -optimize.
    lib = "package { public class Helper { public static var n:int = 7; } }\n"
    use = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
           "  public function Main() { trace(Helper.n); }\n} }\n")
    for name, extra in (
        ("include", ["-includes=Helper"]),
        ("frame", ["-frames.frame=extra,Helper"]),
        ("extern", ["-externs=Helper"]),
    ):
        add(out, cands, f"opt-r3-link-{name}-00",
            {"Main.as": use, "Helper.as": lib}, "Main.as",
            ["-optimize=true", *extra])

    fresh = [c for c in cands if c["id"] not in known]
    manifest_path.write_text(json.dumps(cands, indent=1) + "\n")
    print(f"emitted {len(fresh)} round-3 candidates ({len(cands)} total) to {out}")
    return fresh


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    emit(pathlib.Path(ap.parse_args().out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
