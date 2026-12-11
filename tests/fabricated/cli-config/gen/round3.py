#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Third-round cli-config cases: PreLink metadata diagnostics, RSL tuples,
services with channels, mime-type targets, help/version precedence, and
explicit-default toggles for the remaining -compiler.* sections.

Only the standard library is used.

Usage: uv run --script round3.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402
from round2 import minlib_swc  # noqa: E402

HELLO_BAD_BG = """package {
[SWF(backgroundColor="red")]
public class HelloBadBg {
    public function HelloBadBg() {}
}
}
"""

HELLO_BAD_FR = """package {
[SWF(frameRate="fast")]
public class HelloBadFr {
    public function HelloBadFr() {}
}
}
"""

HELLO_BAD_SCRIPT = """package {
[SWF(scriptTimeLimit="long")]
public class HelloBadScript {
    public function HelloBadScript() {}
}
}
"""

RCLS_A = """package rcls {
[RemoteClass(alias="DupAlias")]
public class A {
    public var x:String;
}
}
"""

RCLS_B = """package rcls {
[RemoteClass(alias="DupAlias")]
public class B {
    public var y:String;
}
}
"""

USE_BOTH = """package {
import rcls.A;
import rcls.B;
public class UseBoth {
    public var a:A;
    public var b:B;
    public function UseBoth() {}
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
  <logging><target class="flex.messaging.log.ConsoleTarget" level="Debug"/></logging>
</services-config>
"""

SVC_NO_CHANNEL = """<?xml version="1.0"?>
<services-config>
  <services>
    <service id="remoting-service" class="flex.messaging.services.RemotingService">
      <destination id="MyDest">
        <properties><source>MyClass</source></properties>
      </destination>
    </service>
  </services>
</services-config>
"""


def emit(root: Path) -> int:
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

    swc = minlib_swc()
    # [SWF] metadata diagnostics (PreLink number/color parsing).
    add("s01-swfbad-bg", [], "bad backgroundColor metadata",
        {"HelloBadBg.as": HELLO_BAD_BG}, "HelloBadBg.as")
    add("s02-swfbad-fr", [], "unparsable frameRate",
        {"HelloBadFr.as": HELLO_BAD_FR}, "HelloBadFr.as")
    add("s03-swfbad-script", [], "unparsable scriptTimeLimit",
        {"HelloBadScript.as": HELLO_BAD_SCRIPT}, "HelloBadScript.as")
    # Remote alias collision warning.
    add("s04-alias-collision", ["-includes=rcls.A", "-includes=rcls.B"],
        "two classes, one RemoteClass alias",
        {"rcls/A.as": RCLS_A, "rcls/B.as": RCLS_B,
         "UseBoth.as": USE_BOTH}, "UseBoth.as")
    # RSL full tuple (path + url + policy + failover + policy).
    add("s05-rsl-full",
        ["-runtime-shared-library-path=minlib.swc,http://e.com/m.swf,"
         "http://e.com/p.xml,http://e.com/m2.swf,http://e.com/p2.xml"],
        "RSL with failover pair", {"minlib.swc": swc})
    # Services with channels (wrapper + checksum paths).
    add("s06-services-ok", ["-compiler.services=svc-ok.xml"],
        "services with channels and logging", {"svc-ok.xml": SVC_OK})
    add("s07-services-nochannel", ["-compiler.services=svc-nochannel.xml"],
        "destination without channels",
        {"svc-nochannel.xml": SVC_NO_CHANNEL})
    # Target mime types.
    add("s08-target-txt", [], "unsupported target extension",
        {"Hello.txt": HELLO_AS}, "Hello.txt")
    # Help/version precedence over config errors.
    add("s09-help-beats-badconfig", ["-help", "-load-config=nosuch.xml"],
        "help wins over missing config", None, "Hello.as", True)
    add("s10-version-beats-badconfig", ["-version", "-load-config=bad.xml"],
        "version wins over bad config",
        {"bad.xml": "<flex-config><bogus/></flex-config>"}, None, True)
    # Empty / odd values that stay valid.
    add("s11-output-empty", ["-o="], "empty output value",
        None, "Hello.as", True)
    add("s12-linkreport-empty", ["-link-report="], "empty link-report value",
        None, "Hello.as", True)
    # Real theme + old platform pins.
    add("s13-theme-spark",
        ["-compiler.theme=${flexlib}/themes/Spark/spark.css"],
        "stock Spark theme via token")
    add("s14-player-old", ["-target-player=10.2"], "old player pin")
    add("s15-swfver-old", ["-swf-version=9"], "old swf version")
    # Explicit defaults (same-value commit branches).
    add("s16-omit-trace-on", ["-compiler.omit-trace-statements=true"])
    add("s17-optimize-on", ["-compiler.optimize=true"])
    add("s18-strict-on", ["-compiler.strict=true"])
    add("s19-accessible-off", ["-compiler.accessible=false"])
    add("s20-report-styles-off",
        ["-compiler.report-invalid-styles-as-warnings=false"])
    add("s21-unused-selector-on",
        ["-compiler.show-unused-type-selector-warnings=true"])
    add("s22-verbose-off", ["-compiler.verbose-stacktraces=false"])
    add("s23-overlap-off", ["-compiler.allow-source-path-overlap=false"])
    add("s24-noincremental-off",
        ["-compiler.disable-incremental-optimizations=false"])
    add("s25-frameloader-on", ["-generate-frame-loader=true"])
    add("s26-static-rsl-off",
        ["-static-link-runtime-shared-libraries=false"])
    # Keep-as3-metadata + JRE font manager + extension points.
    add("s27-as3-metadata",
        ["-compiler.keep-as3-metadata=Bindable,RemoteClass"])
    add("s28-jre-fonts",
        ["-compiler.fonts.managers=flash.fonts.JREFontManager"])
    add("s29-locale-bundles-main",
        ["-include-resource-bundles=collections", "-locale=en_US"],
        "bundles linked into a normal app",
        {"collections.properties": (
            "# minimal stand-in resource bundle\ngreeting=hello\n")})
    add("s30-separator", ["--", "Hello.as"],
        "lone -- ends option parsing", None, "Hello.as", True)
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} round-3 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
