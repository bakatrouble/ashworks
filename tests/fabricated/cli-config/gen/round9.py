#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Ninth-round cli-config cases: last targeted probes (duplicate vars in one
file, console projector without optimization, FlexInit metadata merges).

Only the standard library is used.

Usage: uv run --script round9.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

META_APP = """<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
<fx:Metadata>
[Event(name="ready", type="flash.events.Event")]
</fx:Metadata>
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

    flex_cfg = flex_home + "/frameworks/flex-config.xml"
    add("q01-dup-in-file",
        ["-load-config=" + flex_cfg, "-load-config=dupvar.xml"],
        "same single-set var twice in one file",
        {"dupvar.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                        "<debug>true</debug><debug>false</debug>"
                        "</compiler></flex-config>\n")})
    add("q02-avmplus-noopt",
        ["-compiler.optimize=false", "-projector=avmplus.exe"],
        "console projector without optimization",
        {"avmplus.exe": "stub-exe-bytes"}, "Hello.as", True)
    add("q03-flexinit-meta",
        ["-compiler.services=svc-ok.xml",
         "-compiler.keep-as3-metadata=Bindable"],
        "MXML metadata merged with kept as3 metadata",
        {"svc-ok.xml": SVC_OK, "MetaApp.mxml": META_APP}, "MetaApp.mxml")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} round-9 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
