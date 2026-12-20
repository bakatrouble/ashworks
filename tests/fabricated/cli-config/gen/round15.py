#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate config-corpus round 15 candidates (FLEX-46).

Driver-surface depth beyond rounds 1-13: services-config loading
(ServicesDependenciesWrapper), runtime-shared-library-path file forms
(RuntimeSharedLibrarySettingsConfiguration), source-path/library-path/
include-libraries/external-library-path driver chains with a real SWC
fixture (frozen link-swc libA.swc, copied bytes), -dump-config
rendering of exotic var shapes (FileConfigurator.formatBuffer), and
remaining CLI/config setter validation shapes. Only the standard
library is used.

Usage: uv run --script round15.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

XML = '<?xml version="1.0"?>\n'
HELLO_FOO = """package {
import com.acme.Foo;
public class Hello {
    public function Hello() {}
    public function run():String { var c:Class = Foo; return "hi"; }
}
}
"""
DUP_AS = """package dup {
public class Dup {
    public function Dup() {}
    public function who():String { return "dup"; }
}
}
"""
HELLO_DUP = """package {
import dup.Dup;
public class Hello {
    public function Hello() {}
    public function run():String { var d:Dup = new Dup(); return d.who(); }
}
}
"""


def cfg(body: str) -> str:
    return XML + f"<flex-config>{body}</flex-config>\n"


def liba_bytes() -> bytes:
    here = Path(__file__).resolve()
    asset = (here.parents[2] / "link-swc" / "assets" / "libA.swc")
    return asset.read_bytes()


def emit(root: Path, flex_home: str) -> int:
    n = 0
    flex_cfg = flex_home + "/frameworks/flex-config.xml"

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False, names_only: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_FOO if "libA.swc" in str(files) else HELLO_AS
        write_case(root, cid, body, args, note, main, bare, names_only)
        n += 1

    def overlay(cid: str, xml_text: str, note: str,
                extra: dict | None = None) -> None:
        files = {"mini.xml": xml_text}
        if extra:
            files.update(extra)
        add(cid, ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
            note, files)

    # --- services config (cfgServices / ServicesDependenciesWrapper) ---
    svc_full = (XML + "<services-config><services>"
                "<service id=\"svc1\">"
                "<message-types><message-type class=\"flex.messaging.messages.AsyncMessage\"/>"
                "</message-types>"
                "<channels><channel id=\"chan1\" ref=\"amf\"/></channels>"
                "</service></services>"
                "<channels><channel-definition id=\"amf\" "
                "class=\"mx.messaging.channels.AMFChannel\">"
                "<endpoint url=\"http://example.com/messagebroker/amf\"/>"
                "</channel-definition></channels></services-config>\n")
    add("g60-services-channels",
        ["-compiler.services=svc-config.xml"], "services with channel+endpoint",
        {"svc-config.xml": svc_full})
    add("g61-services-malformed",
        ["-compiler.services=svc-config.xml"], "services file not XML",
        {"svc-config.xml": "this is not xml\n"})
    add("g62-services-empty",
        ["-compiler.services=svc-config.xml"], "services file empty",
        {"svc-config.xml": ""})
    overlay("g63-services-file-form",
            cfg("<compiler><services>svc-config.xml</services></compiler>"),
            "services var from config file",
            {"svc-config.xml": svc_full})

    # --- runtime-shared-library-path file forms ---
    lib = liba_bytes()
    overlay("g64-rsl-file-form",
            cfg("<compiler><runtime-shared-library-path>"
                "<path-element>libA.swc</path-element>"
                "<rsl-url>http://example.com/libA.swf</rsl-url>"
                "</runtime-shared-library-path></compiler>"),
            "RSL path-element+rsl-url from file", {"libA.swc": lib})
    overlay("g65-rsl-file-policy",
            cfg("<compiler><runtime-shared-library-path>"
                "<path-element>libA.swc</path-element>"
                "<rsl-url>http://example.com/libA.swf</rsl-url>"
                "<policy-file-url>http://example.com/crossdomain.xml"
                "</policy-file-url>"
                "</runtime-shared-library-path></compiler>"),
            "RSL with policy-file-url from file", {"libA.swc": lib})
    overlay("g66-rsl-file-no-url",
            cfg("<compiler><runtime-shared-library-path>"
                "<path-element>libA.swc</path-element>"
                "</runtime-shared-library-path></compiler>"),
            "RSL path-element only from file", {"libA.swc": lib})
    overlay("g67-rsl-file-missing-swc",
            cfg("<compiler><runtime-shared-library-path>"
                "<path-element>nosuch.swc</path-element>"
                "<rsl-url>http://example.com/nosuch.swf</rsl-url>"
                "</runtime-shared-library-path></compiler>"),
            "RSL swc missing from file")

    # --- driver path chains with a real SWC ---
    add("g70-sourcepath-cli-missing",
        ["-compiler.source-path=nosuchdir"], "CLI source-path missing dir")
    add("g71-sourcepath-dup-class",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
        "duplicate class in two source-path dirs",
        {"Hello.as": HELLO_DUP,
         "mini.xml": cfg("<compiler><source-path>"
                         "<path-element>dirA</path-element>"
                         "<path-element>dirB</path-element>"
                         "</source-path></compiler>"),
         "dirA/dup/Dup.as": DUP_AS, "dirB/dup/Dup.as": DUP_AS})
    add("g72-sourcepath-same-twice",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
        "same source-path entry twice",
        {"mini.xml": cfg("<compiler><source-path>"
                         "<path-element>dirA</path-element>"
                         "<path-element>dirA</path-element>"
                         "</source-path></compiler>"),
         "dirA/.keep": ""})
    add("g73-library-path-real-swc",
        ["-compiler.library-path=libs"], "library-path with real SWC",
        {"libs/libA.swc": lib})
    add("g74-include-libraries-real-swc",
        ["-compiler.include-libraries=libs/libA.swc"],
        "include-libraries with real SWC", {"libs/libA.swc": lib})
    add("g75-external-library-real-swc",
        ["-compiler.external-library-path+=libs/libA.swc"],
        "external-library-path with real SWC", {"libs/libA.swc": lib})
    overlay("g76-library-path-file-real-swc",
            cfg("<compiler><library-path append=\"false\">"
                "<path-element>libs</path-element></library-path>"
                "</compiler>"),
            "library-path file form with real SWC (no default libs)",
            {"libs/libA.swc": lib})

    # --- dump-config rendering of exotic shapes ---
    add("g80-dump-exotic",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml",
         "-dump-config=dump.xml"],
        "dump renders named-arg + long vars",
        {"mini.xml": cfg("<default-size><width>800</width>"
                         "<height>600</height></default-size>"
                         "<benchmark-time-filter>7"
                         "</benchmark-time-filter>")})
    add("g81-dump-rsl",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml",
         "-dump-config=dump.xml"],
        "dump renders RSL path var",
        {"mini.xml": cfg("<compiler><runtime-shared-library-path>"
                         "<path-element>libA.swc</path-element>"
                         "<rsl-url>http://example.com/libA.swf</rsl-url>"
                         "</runtime-shared-library-path></compiler>"),
         "libA.swc": lib})
    add("g82-dump-append-locale",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml",
         "-dump-config=dump.xml"],
        "dump after locale append=true",
        {"mini.xml": cfg("<compiler><locale append=\"true\">"
                         "<locale-element>en_US</locale-element>"
                         "</locale></compiler>")})

    # --- CLI forms / remaining setter validation ---
    add("g85-cli-defsize-onearg",
        ["-default-size=800"], "CLI multi-arg var given one arg")
    add("g86-cli-loadconfig-space",
        ["-load-config", "mini.xml"], "space form -load-config",
        {"mini.xml": cfg("<compiler><debug>true</debug></compiler>")})
    add("g87-cli-configname-missing",
        ["+configname=nosuchcfg"], "configname with no config file")
    add("g88-cli-plusplus-flexlib",
        ["++flexlib=" + flex_home + "/frameworks"], "gnu-style ++flexlib token")
    add("g90-signature-dir-missing",
        ["-compiler.signature-directory=nosuchdir"],
        "signature directory does not exist")
    add("g91-local-fonts-snapshot-bad",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
        "malformed local fonts snapshot",
        {"mini.xml": cfg("<compiler><fonts><local-fonts-snapshot>"
                         "bad.ser</local-fonts-snapshot></fonts>"
                         "</compiler>"),
         "bad.ser": b"not a serialized snapshot\x00\x01\x02"})
    add("g92-min-supported-cli-valid",
        ["-compiler.minimum-supported-version=3.0"],
        "valid minimum-supported-version on CLI")
    add("g93-namespace-manifest-valid",
        ["-compiler.namespaces.namespace=http://example.com/foo,manifest.xml"],
        "valid namespace manifest with MXML use",
        {"Hello.mxml": ('<?xml version="1.0"?>\n'
                        '<foo:App xmlns:foo="http://example.com/foo"/>\n'),
         "manifest.xml": ('<?xml version="1.0"?>\n<componentPackage>'
                          '<component class="foo.App" '
                          'id="App"/></componentPackage>\n'),
         "foo/App.as": ("package foo {\npublic class App {\n"
                        "    public function App() {}\n    "
                        "public function run():String { return \"hi\"; }\n}\n}\n")},
        main="Hello.mxml")

    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"round15: wrote {n} cases to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
