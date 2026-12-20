#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Fifth-round cli-config cases: the -help topic sweep plus remaining
micro-probes (usage-text branches per option, token split forms, projector
executables, unwritable outputs, managed destinations, versioned catalogs).

Only the standard library is used.

Usage: uv run --script round5.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402
from round2 import minlib_swc  # noqa: E402
from round4 import verlib_swc  # noqa: E402


OLD_CATALOG = """<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions minimumSupportedVersion="3.0.0" version="1.0" flexVersion="3.0.0" flexBuild="123456"/>
  <features>
    <feature-script-deps/>
    <feature-files/>
  </features>
  <libraries>
    <library path="library.swf">
      <script name="OldLib" mod="123" width="100">
        <def id="OldLib"/>
      </script>
    </library>
  </libraries>
  <files>
  </files>
</swc>
"""


def oldlib_swc() -> bytes:
    import io
    import zipfile
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("catalog.xml", OLD_CATALOG)
        z.writestr("library.swf", b"FWS" + b"\x00" * 64)
    return buf.getvalue()

MANAGED_APP = """package {
[Managed(destination="MyDest")]
public class ManagedBean {
    public var name:String;
    public function ManagedBean() {}
}
}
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

TOPICS = [
    "metadata", "fonts", "namespace", "theme", "services", "define",
    "frames", "rsl", "libraries", "include", "output", "licenses",
    "dump-config", "load-config", "locale", "strict", "optimize", "debug",
    "source-path", "externs", "target-player", "swf-version", "tools-locale",
    "context-root", "library-path", "external-library-path", "version",
    "warnings", "show-actionscript-warnings", "compiler", "as3", "benchmark",
]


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

    for i, topic in enumerate(TOPICS):
        add(f"p{i:02d}-help-{topic}", ["-help", topic],
            f"help for {topic}", None, None, True)
    add("p40-help-aliases-debug", ["-help", "aliases", "debug"],
        "alias-sorted debug help", None, None, True)
    add("p41-help-details-debug", ["-help", "details", "debug"],
        "detailed debug help", None, None, True)
    add("p42-help-aliases-locale", ["-help", "aliases", "locale"],
        "alias-sorted locale help", None, None, True)
    # Split-form plus tokens.
    add("p43-plus-space", ["+flexlib", flex_home + "/frameworks"],
        "plus-token with a separate value", None, "Hello.as", True)
    # Projector executable (console link path).
    add("p44-avmplus", ["-projector=avmplus.exe"],
        "projector executable target", {"avmplus.exe": "stub-exe-bytes"},
        "Hello.as", True)
    add("p45-avmplus-out", ["-projector=avmplus.exe", "-output=out.exe"],
        "projector with explicit output",
        {"avmplus.exe": "stub-exe-bytes"}, "Hello.as", True)
    # Unwritable outputs.
    add("p46-output-proc", ["-link-report=link-report.xml",
                             "-output=/proc/out.swf"],
        "output where files cannot be created", None, "Hello.as", True)
    add("p47b-managed-noservices", ["-includes=ManagedBean2"],
        "managed destination without any services file",
        {"ManagedBean2.as": MANAGED_APP.replace("ManagedBean", "ManagedBean2")},
        "ManagedBean2.as")
    # Managed destination (lazy-association paths).
    add("p47-managed",
        ["-compiler.services=svc-ok.xml", "-includes=ManagedBean"],
        "managed bean against services",
        {"svc-ok.xml": SVC_OK, "ManagedBean.as": MANAGED_APP},
        "ManagedBean.as")
    # Old-version catalogs (lib-version compatibility path).
    add("p48-swclib-version",
        ["-compiler.library-path=oldlib.swc"],
        "swc with a pre-1.2 lib version",
        {"oldlib.swc": oldlib_swc(),
         "UseIt.as": "package {\npublic class UseIt {\n"
                     " public function UseIt() {}\n}\n}\n"}, "UseIt.as")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} round-5 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
