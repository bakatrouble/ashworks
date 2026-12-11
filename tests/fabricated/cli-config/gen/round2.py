#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Second-round cli-config cases: RSL lifecycles, resource modules, output
shapes, frames, tokens on the command line, and leftovers from the probe
matrix (keep-all-type-selectors, explicit as3/es, tools-locale, externs).

Only the standard library is used.

Usage: uv run --script round2.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

COLLECTIONS_PROPS = """# minimal stand-in resource bundle for the cli-config area
greeting=hello
farewell=bye
"""

MINLIB_CATALOG = """<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions>
    <swc version="1.2"/>
    <flex version="4.16.1" build="20171115"/>
  </versions>
  <features>
    <feature-script-deps/>
    <feature-files/>
  </features>
  <libraries>
    <library path="library.swf">
      <script name="FakeLib" mod="123" width="100">
        <def id="FakeLib"/>
      </script>
    </library>
  </libraries>
  <files>
  </files>
</swc>
"""

FRAME_APP = """package {
[Frame(factoryClass="Hello")]
public class Hello {
    public function Hello() {}
    public function run():String { return "hi"; }
}
}
"""


def minlib_swc() -> bytes:
    import io
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("catalog.xml", MINLIB_CATALOG)
        z.writestr("library.swf", b"FWS" + b"\x00" * 64)
    return buf.getvalue()


def emit(root: Path) -> int:
    n = 0

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False, names_only: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare, names_only)
        n += 1

    swc = minlib_swc()
    # Runtime shared libraries against a hand-made (unsigned) local SWC.
    add("r01-rsl-minlib", ["-runtime-shared-library-path=minlib.swc,"
                           "http://example.com/m.swf"],
        "RSL with local unsigned swc", {"minlib.swc": swc})
    add("r02-rsl-failover",
        ["-runtime-shared-library-path=minlib.swc,http://example.com/m.swf,"
         "http://example.com/policy.xml"],
        "RSL with policy failover", {"minlib.swc": swc})
    add("r03-rsl-nourl", ["-runtime-shared-library-path=minlib.swc"],
        "RSL path without its url", {"minlib.swc": swc})
    add("r04-rsl-urls-only",
        ["-runtime-shared-libraries=http://example.com/m.swf"],
        "URL-only RSL list")
    add("r05-rsl-linked", ["-runtime-shared-library-path=minlib.swc,"
                            "http://example.com/m.swf"],
        "RSL with a factoryClass frame", {"minlib.swc": swc,
                                          "Hello.as": FRAME_APP})
    add("r06-rsl-domain",
        ["-rsl-domain=example.com",
         "-runtime-shared-library-path=minlib.swc,"
         "http://example.com/m.swf"],
        "RSL application-domain alias", {"minlib.swc": swc})

    # Resource modules (no target file): compilingResourceModule path.
    add("r07-resource-module",
        ["-include-resource-bundles=collections", "-locale=en_US",
         "-output=output.swf"],
        "resource module, no target (random class names: names-only tags)",
        {"collections.properties": COLLECTIONS_PROPS}, None, True, True)
    add("r08-resource-module-bad",
        ["-include-resource-bundles=nosuchbundle", "-locale=en_US"],
        "unresolvable bundle", None, None, True)

    # Output shapes.
    add("r09-output-swc", ["-link-report=link-report.xml", "-output=out.swc"],
        "SWC output from mxmlc", None, "Hello.as", True)
    add("r10-output-subdir",
        ["-link-report=link-report.xml", "-output=sub/out.swf"],
        "output into a fresh subdir", None, "Hello.as", True)
    add("r11-frames-valid", ["-frames.frame=main,flash.display.Sprite"],
        "valid frame label")
    add("r12-projector-file", ["-projector=Hello.as"], "projector file set")

    # Leftovers from the probe matrix.
    add("r13-keep-selectors", ["-compiler.keep-all-type-selectors=true"],
        "keep-all-type-selectors, dotted")
    add("r14-keep-selectors-bare", ["-keep-all-type-selectors=true"],
        "keep-all-type-selectors alias form (undocumented)")
    add("r15-externs-bad-class", ["-externs=NoSuchClass"],
        "extern of an unknown class")
    add("r16-as3-explicit", ["-as3=true", "-es=false", "-strict=true"],
        "explicit valid as3/es/strict triple")
    add("r17-tools-locale-ok", ["-tools-locale=en_US"], "valid tools locale")
    add("r18-define-empty", ["-define=CONFIG::a,"],
        "define with an empty value")
    add("r19-locale-empty", ["-locale="], "empty locale list")
    add("r20-sp-token", ["-compiler.source-path=${flexlib}/libs"],
        "flexlib token on the command line")
    add("r21-includes-real", ["-includes=mx.controls.Button"],
        "include of a framework class")
    add("r22-dump-subdir", ["-dump-config=sub/dump.xml"],
        "dump-config into a missing dir", None, "Hello.as", True)
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} round-2 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
