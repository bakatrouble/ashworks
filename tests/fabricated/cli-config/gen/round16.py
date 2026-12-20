#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate config-corpus round 16 candidates (FLEX-46, wave 2).

Reachable lines still uncovered after wave 1: ServicesDependenciesWrapper
(services-config parse + channel-class harvest), runtime-shared-library-path
file forms (top-level, not under <compiler>), namespace manifest handling,
and remaining config-file validation shapes. Standard library only.

Usage: uv run --script round16.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

XML = '<?xml version="1.0"?>\n'


def cfg(body: str) -> str:
    return XML + f"<flex-config>{body}</flex-config>\n"


def liba_bytes() -> bytes:
    here = Path(__file__).resolve()
    return (here.parents[2] / "link-swc" / "assets" / "libA.swc").read_bytes()


def emit(root: Path, flex_home: str) -> int:
    n = 0
    flex_cfg = flex_home + "/frameworks/flex-config.xml"

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False, names_only: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare, names_only)
        n += 1

    def overlay(cid: str, xml_text: str, note: str,
                extra: dict | None = None) -> None:
        files = {"mini.xml": xml_text}
        if extra:
            files.update(extra)
        add(cid, ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
            note, files)

    lib = liba_bytes()

    # --- services-config (ServicesDependenciesWrapper) ---
    svc_ok = (XML + "<services-config><services>"
              "<service id=\"svc1\" class=\"flex.messaging.services.RemotingService\">"
              "<message-types><message-type class=\"flex.messaging.messages.RemotingMessage\""
              " operation=\"true\"/></message-types>"
              "<channels><channel ref=\"amf\"/></channels>"
              "</service></services>"
              "<channels><channel-definition id=\"amf\" "
              "class=\"mx.messaging.channels.AMFChannel\">"
              "<endpoint url=\"http://example.com/messagebroker/amf\" "
              "class=\"flex.messaging.endpoints.AMFEndpoint\"/>"
              "</channel-definition></channels></services-config>\n")
    add("s10-services-valid", ["-compiler.services=svc-config.xml"],
        "valid services config with channel classes", {"svc-config.xml": svc_ok})
    svc_chan = (XML + "<services-config><services>"
                "<service id=\"svc1\" class=\"flex.messaging.services.RemotingService\">"
                "<channels><channel class=\"mx.messaging.channels.AMFChannel\"/></channels>"
                "</service></services></services-config>\n")
    add("s11-services-channel-class", ["-compiler.services=svc-config.xml"],
        "inline channel class", {"svc-config.xml": svc_chan})
    overlay("s12-services-file-form",
            cfg("<compiler><services>svc-config.xml</services></compiler>"),
            "services var from config", {"svc-config.xml": svc_ok})
    add("s13-services-no-services", ["-compiler.services=svc-config.xml"],
        "services config without services block",
        {"svc-config.xml": XML + "<services-config/>"})

    # --- RSL top-level (not under <compiler>) ---
    overlay("s20-rsl-top-file",
            cfg("<runtime-shared-library-path>"
                "<path-element>libA.swc</path-element>"
                "<rsl-url>http://example.com/libA.swf</rsl-url>"
                "</runtime-shared-library-path>"),
            "top-level RSL var in file", {"libA.swc": lib})
    overlay("s21-rsl-top-no-url",
            cfg("<runtime-shared-library-path>"
                "<path-element>libA.swc</path-element>"
                "</runtime-shared-library-path>"),
            "top-level RSL without URL", {"libA.swc": lib})
    overlay("s22-rsl-top-policy",
            cfg("<runtime-shared-library-path>"
                "<path-element>libA.swc</path-element>"
                "<rsl-url>http://example.com/libA.swf</rsl-url>"
                "<policy-file-url>http://example.com/crossdomain.xml</policy-file-url>"
                "</runtime-shared-library-path>"),
            "top-level RSL with policy URL", {"libA.swc": lib})
    overlay("s23-rsl-top-missing",
            cfg("<runtime-shared-library-path>"
                "<path-element>nosuch.swc</path-element>"
                "<rsl-url>http://example.com/nosuch.swf</rsl-url>"
                "</runtime-shared-library-path>"),
            "top-level RSL missing SWC")

    # --- namespace manifest with valid MXML language namespace ---
    mxml = ('<?xml version="1.0"?>\n'
            '<App xmlns="http://ns.adobe.com/mxml/2009" '
            'xmlns:fx="http://ns.adobe.com/mxml/2009" '
            'xmlns:foo="http://example.com/foo"/>\n')
    add("s30-namespace-manifest",
        ["-compiler.namespaces.namespace=http://example.com/foo,manifest.xml"],
        "namespace manifest with MXML 2009 language ns",
        {"App.mxml": mxml,
         "manifest.xml": (XML + "<componentPackage><component class=\"foo.App\" "
                          "id=\"App\"/></componentPackage>\n"),
         "foo/App.as": ("package foo {\npublic class App {\n"
                        "    public function App() {}\n"
                        "    public function run():String { return \"hi\"; }\n}\n}\n")},
        main="App.mxml")
    # s31 needs App.mxml as the target, so emit it directly.
    write_case(root, "s31-namespace-file-form",
               {"App.mxml": mxml,
                "manifest.xml": (XML + "<componentPackage><component class=\"foo.App\" "
                                 "id=\"App\"/></componentPackage>\n"),
                "foo/App.as": ("package foo {\npublic class App {\n"
                               "    public function App() {}\n"
                               "    public function run():String { return \"hi\"; }\n}\n}\n"),
                "mini.xml": cfg("<compiler><namespaces><namespace>"
                    "<uri>http://example.com/foo</uri>"
                    "<manifest>manifest.xml</manifest>"
                    "</namespace></namespaces></compiler>")},
               ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
               "namespace from config file", "App.mxml")
    n += 1

    # --- further config-file validation shapes ---
    overlay("s40-append-locale-off",
            cfg("<compiler><locale append=\"false\">"
                "<locale-element>en_US</locale-element></locale></compiler>"),
            "locale append=false replaces defaults")
    overlay("s41-dup-list-append",
            cfg("<compiler><library-path append=\"true\">"
                "<path-element>libs</path-element></library-path>"
                "<library-path append=\"true\">"
                "<path-element>libs2</path-element></library-path></compiler>"),
            "repeated append list var", {"libs/.keep": "", "libs2/.keep": ""})
    overlay("s42-size-by-name-reverse",
            cfg("<default-size><height>600</height><width>800</width></default-size>"),
            "named args reversed by name")
    overlay("s43-limits-duplicate-depth",
            cfg("<default-script-limits>"
                "<max-recursion-depth>2000</max-recursion-depth>"
                "<max-recursion-depth>3000</max-recursion-depth>"
                "<max-execution-time>120</max-execution-time>"
                "</default-script-limits>"),
            "duplicate depth named arg")
    overlay("s44-bool-caps-invalid",
            cfg("<compiler><strict>TRUE</strict></compiler>"),
            "strict TRUE accepted by commit")
    overlay("s45-int-negative-frame",
            cfg("<default-frame-rate>-1</default-frame-rate>"),
            "negative frame rate")
    overlay("s46-long-hex",
            cfg("<benchmark-time-filter>0x10</benchmark-time-filter>"),
            "Long.decode hex benchmark filter")
    overlay("s47-unknown-nested-child",
            cfg("<compiler><boguschild><foo>bar</foo></boguschild></compiler>"),
            "unknown child config element")

    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"round16: wrote {n} cases to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
