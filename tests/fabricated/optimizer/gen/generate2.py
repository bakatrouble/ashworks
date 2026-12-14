"""Round-2 candidates: console-projector PostLink path and metadata/debug shapes.

Round 1 showed the reachable optimizer gains were concentrated in ASC
metadata/position metadata; the console `PostLink.run(ConsoleApplication)`
and `merge(List<byte[]>, ...)` path (PostLink.java:70-93, 427+) is still
uncovered because baseline projector cases fail before linking. Supplying a
tiny stand-in avmplus.exe makes that path reachable. Also vary metadata
names and debug-position shapes against the optimizer-enabled path.
"""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import pathlib


def add(out: pathlib.Path, cands: list[dict], cid: str, files: dict,
        main: str, argv: list[str]) -> None:
    d = out / cid
    d.mkdir(parents=True, exist_ok=True)
    for rel, val in files.items():
        p = d / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(val if isinstance(val, bytes) else val.encode())
    cands.append({"id": cid, "main": main, "argv": list(argv)})


def emit(out: pathlib.Path) -> list[dict]:
    manifest_path = out / "manifest.json"
    cands = json.loads(manifest_path.read_text()) if manifest_path.exists() else []
    known = {c["id"] for c in cands}
    proj = b"MZ\x00\x00stub-projector\n"

    simple = ("package { import flash.display.Sprite; public class Main extends Sprite {\n"
              "  public function Main() { var a:int = 1 + 2; trace(a); }\n"
              "} }\n")
    helper = ("package { public class Helper { public static function n():int { return 7; } } }\n")
    two = simple.replace("var a:int = 1 + 2", "var a:int = Helper.n()")

    # Console path: fake projector makes LinkerAPI.linkConsole + PostLink.run(app) reachable.
    for name, flags in (
        ("opt", ["-optimize=true"]),
        ("noopt", ["-optimize=false"]),
        ("debug", ["-optimize=true", "-debug=true"]),
        ("default", []),
    ):
        add(out, cands, f"opt-r2-proj-{name}-00",
            {"Main.as": simple, "avmplus.exe": proj}, "Main.as",
            ["-projector=avmplus.exe", *flags])
    for name, flags in (("opt", ["-optimize=true"]), ("noopt", ["-optimize=false"])):
        add(out, cands, f"opt-r2-proj-twoabc-{name}-00",
            {"Main.as": two, "Helper.as": helper, "avmplus.exe": proj}, "Main.as",
            ["-projector=avmplus.exe", *flags])
    # MXML cannot be linked as a console application (SystemManager unresolved).

    # Metadata names and version handling under the optimizer-enabled path.
    meta_items = (
        ("version", '[Version("1.0")]', ["-keep-as3-metadata+=Version"]),
        ("custom", '[Custom("x", "y")]', ["-keep-as3-metadata+=Custom"]),
        ("bindable", '[Bindable]', []),
    )
    for name, ann, extra in meta_items:
        src = ("package { import flash.display.Sprite;\n" + ann +
               " public class Main extends Sprite {\n"
               "  " + ann + " public var v:int = 1;\n"
               "  public function Main() { trace(v); }\n} }\n")
        add(out, cands, f"opt-r2-meta-{name}-00", {"Main.as": src}, "Main.as",
            ["-optimize=true", *extra])

    # Debug-position metadata over richer definition shapes (optimizer on).
    shapes = (
        ("params", '''package { import flash.display.Sprite; public class Main extends Sprite {
 public function Main() {}
 public function run(a:int, ...rest):int { for (var i:int = 0; i < a; i++) {} return a; }
} }
''', []),
        ("switch", '''package { import flash.display.Sprite; public class Main extends Sprite {
 public function Main() { switch (int(Math.random() * 3)) { case 0: trace(0); break; default: trace(1); } }
} }
''', []),
        ("ns", '''package { import flash.display.Sprite; public class Main extends Sprite {
 public namespace ns; ns function f():void { trace(1); }
 public function Main() { ns::f(); }
} }
''', []),
    )
    for name, src, extra in shapes:
        for pol in ("on", "off"):
            add(out, cands, f"opt-r2-dbg-{name}-{pol}-00", {"Main.as": src}, "Main.as",
                [f"-optimize={pol == 'on' and 'true' or 'false'}", "-debug=true", *extra])

    fresh = [c for c in cands if c["id"] not in known]
    manifest_path.write_text(json.dumps(cands, indent=1) + "\n")
    print(f"emitted {len(fresh)} round-2 candidates ({len(cands)} total) to {out}")
    return fresh


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    emit(pathlib.Path(ap.parse_args().out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
