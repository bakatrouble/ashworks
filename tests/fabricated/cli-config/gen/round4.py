#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Fourth-round cli-config cases: the leftovers from line-level analysis.

Targets, per the final-coverage gap read: versioned-SWC dependency filtering,
module includes, style-driven background colors, incremental cache failures,
framework RSL codegen, isolate-styles/compat-3 theme swap, duplicate
keep-as3-metadata, bad -define names, defaults-css-files, local font paths,
GreaterThanZero/BadMetadataCombo/BadFrameParameters/IllegalDimensions/
NamespaceMissingManifest/Token diagnostics, MXML+services lazy paths, and
usage-text variants. Only the standard library is used.

Usage: uv run --script round4.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402
from round2 import minlib_swc, COLLECTIONS_PROPS  # noqa: E402

VER_CATALOG = """<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions minimumSupportedVersion="99.0.0" version="1.2" flexVersion="4.16.1" flexBuild="20171115"/>
  <features>
    <feature-script-deps/>
    <feature-files/>
  </features>
  <libraries>
    <library path="library.swf">
      <script name="VerLib" mod="123" width="100">
        <def id="VerLib"/>
      </script>
    </library>
  </libraries>
  <files>
  </files>
</swc>
"""

USE_VERLIB = """package {
import VerLib;
public class UseVerLib {
    public var v:VerLib;
    public function UseVerLib() {}
}
}
"""

STYLE_APP = """<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
<fx:Style>
global { background-color: notacolor; }
</fx:Style>
</s:Application>
"""

SVC_APP = """<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
<fx:Declarations>
<mx:RemoteObject id="ro" destination="MyDest"/>
</fx:Declarations>
</s:Application>
"""

SVC_OK = """<?xml version="1.0"?>
<services-config>
  <services>
    <service id="remoting-service" class="flex.messaging.services.RemotingService">
      <destination id="MyDest">
        <channels><channel ref="my-amf"/></channels>
        <properties><source>MyClass</source></properties>
      </destination>
    </service>
  </services>
  <channels>
    <channel-definition id="my-amf" class="mx.messaging.channels.AMFChannel">
      <endpoint url="http://localhost:8080/messagebroker/amf" class="flex.messaging.endpoints.AMFEndpoint"/>
    </channel-definition>
  </channels>
</services-config>
"""


def verlib_swc() -> bytes:
    import io
    import zipfile
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("catalog.xml", VER_CATALOG)
        z.writestr("library.swf", b"FWS" + b"\x00" * 64)
    return buf.getvalue()


def emit(root: Path, flex_home: str) -> int:
    n = 0

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare)
        n += 1

    fw = flex_home + "/frameworks/libs/framework.swc"
    # Version-filtered SWC dependency.
    add("t01-verlib", ["-compiler.library-path=verlib.swc"],
        "dependency on a future-versioned swc",
        {"verlib.swc": verlib_swc(), "UseVerLib.as": USE_VERLIB},
        "UseVerLib.as")
    add("t02-verlib-include", ["-includes=VerLib", "-compiler.library-path=verlib.swc"],
        "include from a future-versioned swc",
        {"verlib.swc": verlib_swc(), "UseVerLib.as": USE_VERLIB},
        "UseVerLib.as")
    # Module include (application-as-component warning).
    add("t03-module-include", ["-includes=mx.modules.Module"])
    # Style-driven background color (pure MXML theme path).
    add("t04-style-badbg", [], "bad style backgroundColor",
        {"StyleApp.mxml": STYLE_APP}, "StyleApp.mxml")
    # Incremental cache failures (shipped output + cache).
    add("t05-inc-miss", ["-compiler.incremental=true"],
        "incremental with output but no cache",
        {"output.swf": b"FWS\x05-only-existence-matters"})
    add("t06-inc-bogus", ["-compiler.incremental=true"],
        "incremental with a corrupt cache",
        {"output.swf": b"FWS\x05-only-existence-matters",
         "output.swf.cache": b"bogus-cache-bytes"})
    # Framework RSL codegen + static skip.
    add("t07-rsl-framework",
        ["-runtime-shared-library-path=" + fw + ",http://e.com/fw.swf"],
        "RSL backed by a linked framework swc")
    add("t08-rsl-static", ["-static-link-runtime-shared-libraries=true",
                           "-runtime-shared-library-path=" + fw + ",http://e.com/fw.swf"],
        "static link suppresses RSL codegen")
    # Isolate-styles + compat-3 theme swap.
    add("t09-isolate-on", ["-compiler.isolate-styles=true"])
    add("t10-isolate-off", ["-compiler.isolate-styles=false"])
    add("t11-compat3", ["-compiler.mxml.compatibility-version=3.0.0"])
    add("t12-compat3-spark",
        ["-compiler.mxml.compatibility-version=3.0.0",
         "-compiler.theme=${flexlib}/themes/Spark/spark.css"],
        "compat-3 swaps Spark for Halo")
    # Config value diagnostics.
    add("t13-define-noname", ["-define=Foo,1"], "define without ::")
    add("t14-define-emptyns", ["-define=::a,1"], "define with empty ns")
    add("t15-as3meta-dup",
        ["-compiler.keep-as3-metadata=Bindable,Bindable"],
        "duplicate as3-metadata collapses")
    add("t16-defaults-css-ok",
        ["-compiler.defaults-css-files=extra.css"],
        "extra defaults css", {"extra.css": "global { color: #ffffff; }\n"})
    add("t17-defaults-css-missing",
        ["-compiler.defaults-css-files=nosuch.css"])
    add("t18-local-fonts-ok", ["-compiler.fonts.local-font-paths=."])
    add("t19-local-fonts-missing",
        ["-compiler.fonts.local-font-paths=nosuchdir"])
    add("t20-framerate-zero", ["-default-frame-rate=0"])
    add("t21-limits-zero", ["-default-script-limits=0,60"])
    add("t22-limits-zero2", ["-default-script-limits=1000,0"])
    add("t23-rawmeta-then-meta",
        ["-raw-metadata=<a/>", "-metadata.title=Hi"],
        "raw metadata plus metadata")
    add("t24-meta-then-rawmeta",
        ["-metadata.title=Hi", "-raw-metadata=<a/>"],
        "metadata plus raw metadata")
    add("t25-namespace-nomanifest",
        ["-compiler.namespaces.namespace=http://example.com/only"],
        "namespace without a manifest")
    add("t26-frame-short", ["-frames.frame=onlylabel"],
        "frame with one parameter")
    add("t27-frame-long", ["-frames.frame=a,b,c"],
        "frame with three parameters")
    add("t28-size-zero", ["-default-size=0,0"])
    add("t29-size-negative", ["-default-size=-100,-100"])
    add("t30-token-novalue", ["+justatoken"],
        "plus-token without a value", None, "Hello.as", True)
    add("t30b-token-trailing", ["+justatoken"],
        "plus-token with nothing after it", None, None, True)
    add("t31-rsl-nourl2", ["-runtime-shared-library-path=minlib.swc,"],
        "RSL path with an empty url", {"minlib.swc": minlib_swc()})
    add("t32-source-is-file", ["-compiler.source-path=Hello.as"],
        "file as a source path")
    add("t33-output-is-dir", ["-output=subdir"],
        "directory as output", {"subdir/.keep": ""})
    add("t34-bundles-nolocale", ["-include-resource-bundles=collections"],
        "bundles without a locale", {"collections.properties":
                                     COLLECTIONS_PROPS}, None, True)
    add("t35-services-mxml",
        ["-compiler.services=svc-ok.xml"],
        "MXML RemoteObject against services",
        {"svc-ok.xml": SVC_OK, "SvcApp.mxml": SVC_APP}, "SvcApp.mxml")
    add("t36-help-details-aliases",
        ["-help", "details", "aliases"], "details sorted by alias",
        None, None, True)
    add("t37-help-three", ["-help", "debug", "locale", "warnings"],
        "three help keywords", None, None, True)
    swc = minlib_swc()
    add("t38-appdomain-bad",
        ["-rsl-domain=minlib.swc,bogus",
         "-runtime-shared-library-path=minlib.swc,http://e.com/m.swf"],
        "bad application-domain value", {"minlib.swc": swc})
    add("t39-appdomain-norsl",
        ["-rsl-domain=minlib.swc,current"],
        "application-domain for an swc with no RSL entry",
        {"minlib.swc": swc})
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} round-4 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
