#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Sixth-round cli-config cases: usage-text branches for aliased vars,
ambiguous/interspersed filespecs, list termination, RSL and file-form
argument diagnostics, console projectors, FlexInit codegen, and the
remaining single-line probes.

Only the standard library is used.

Usage: uv run --script round6.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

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

    # Usage text for aliased vars (sesaila branch) and details.
    for i, topic in enumerate(["library-path", "output", "source-path",
                               "keep", "rsl", "externs", "load-config"]):
        add(f"u{i:02d}-help-details-{topic}", ["-help", "details", topic],
            f"detailed help for {topic}", None, None, True)
    # Filespec order diagnostics.
    add("u10-locale-space", ["-compiler.locale", "en_US"],
        "greedy list with no terminator", None, "Hello.as", True)
    add("u11-locale-terminated", ["-locale", "en_US", "-o=output.swf"],
        "list terminated by another option", None, "Hello.as", True)
    add("u12-interspersed", ["Hello.as", "-compiler.debug"],
        "filespec, flag, filespec", None, "Hello.as", True)
    # RSL middle-empty url.
    add("u13-rsl-emptymid",
        ["-runtime-shared-library-path=minlib.swc,,http://e.com/m.swf"],
        "RSL with an empty middle url", {"minlib.swc": b"FWS" + b"\x00" * 64})
    # File-form argument diagnostics.
    add("u14-file-missing-arg",
        ["-load-config=" + flex_home + "/frameworks/flex-config.xml",
         "-load-config=half.xml"],
        "named arg missing in a file",
        {"half.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                      "<default-size><width>800</width></default-size>"
                      "</flex-config>\n")})
    add("u15-file-unexpected-arg",
        ["-load-config=" + flex_home + "/frameworks/flex-config.xml",
         "-load-config=extra-arg.xml"],
        "unknown named arg in a file",
        {"extra-arg.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                           "<default-size><width>800</width><height>600</height>"
                           "<depth>1</depth></default-size></flex-config>\n")})
    add("u16-file-bad-bool",
        ["-load-config=" + flex_home + "/frameworks/flex-config.xml",
         "-load-config=badbool2.xml"],
        "non-boolean for a boolean in a file",
        {"badbool2.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                          "<debug>5</debug></compiler></flex-config>\n")})
    add("u17-debug-append", ["-compiler.debug+=true"],
        "append on a single-set boolean")
    add("u18-rsl-domain-ok",
        ["-rsl-domain=minlib.swc,current",
         "-runtime-shared-library-path=minlib.swc,http://e.com/m.swf"],
        "valid application domain",
        {"minlib.swc": b"FWS" + b"\x00" * 64})
    # Console projector (linkConsole + .exe naming).
    add("u19-avmplus-noout", ["-projector=avmplus.exe"],
        "console projector, default output",
        {"avmplus.exe": "stub-exe-bytes"}, "Hello.as", True)
    # FlexInit codegen (MXML + keep).
    add("u20-flexinit-keep",
        ["-compiler.services=svc-ok.xml",
         "-compiler.keep-generated-actionscript=true"],
        "MXML services app with kept generated sources",
        {"svc-ok.xml": SVC_OK, "SvcApp.mxml": SVC_APP}, "SvcApp.mxml")
    add("u21-flexinit-keep-blocked",
        ["-compiler.keep-generated-actionscript=true"],
        "kept generated sources with a blocking file",
        {"SvcApp.mxml": SVC_APP, "generated": "not-a-directory"},
        "SvcApp.mxml")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} round-6 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
