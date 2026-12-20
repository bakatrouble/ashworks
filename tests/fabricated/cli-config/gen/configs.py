#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate load-config / flex-config layering cases for cli-config.

Covers the Mxmlc.processConfiguration config chain: default flex-config,
explicit -load-config (replace vs += append), multi-file chains, the
auto-loaded <Target>-config.xml project file, token substitution, configname
variants, and every FileConfigurator/ConfigurationException error shape the
reference produces for bad config files. Only the standard library is used.

Usage: uv run --script configs.py --out <staging-dir> --flex-home <path>
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

MINI_DEBUG = ("<?xml version=\"1.0\"?>\n<flex-config>"
              "<compiler><debug>true</debug></compiler></flex-config>\n")
MINI_OPT = ("<?xml version=\"1.0\"?>\n<flex-config>"
            "<compiler><optimize>false</optimize></compiler></flex-config>\n")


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

    # Layering over the default flex-config (valid compiles).
    add("c01-explicit-default", ["-load-config=" + flex_cfg],
        "explicit default config")
    add("c02-overlay", ["-load-config=" + flex_cfg, "-load-config=mini.xml"], "default plus overlay",
        {"mini.xml": MINI_DEBUG}, "Hello.as", False, True)
    add("c03-chain3", ["-load-config=" + flex_cfg, "-load-config=mini.xml",
                       "-load-config=extra.xml"], "three-file chain",
        {"mini.xml": MINI_DEBUG, "extra.xml": MINI_OPT}, "Hello.as", False, True)
    add("c04-append-keeps-default", ["-load-config+=mini.xml"],
        "append keeps the default flex-config",
        {"mini.xml": MINI_DEBUG}, "Hello.as", False, True)
    add("c05-project-file", [], "auto Hello-config.xml layer",
        {"Hello-config.xml": MINI_DEBUG}, "Hello.as", False, True)
    add("c06-project-plus-explicit",
        ["-load-config=" + flex_cfg], "project file plus explicit",
        {"Hello-config.xml": MINI_OPT})
    add("c07-tokens", ["-load-config=" + flex_cfg, "-load-config=tok.xml"],
        "flexlib/configname token substitution",
        {"tok.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                     "<compiler><locale><locale-element>en_US</locale-element>"
                     "</locale></compiler>"
                     "<compiler><theme><filename>${flexlib}/themes/Spark/spark.css"
                     "</filename></theme></compiler></flex-config>\n")})
    add("c08-flexlib-token", ["+flexlib=" + flex_home + "/frameworks",
                              "-load-config=" + flex_cfg],
        "explicit flexlib token")
    add("c09-named-args", ["-load-config=" + flex_cfg, "-load-config=named.xml"],
        "named child elements in a file",
        {"named.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                       "<default-size><width>800</width><height>600</height>"
                       "</default-size><default-script-limits>"
                       "<max-recursion-depth>2000</max-recursion-depth>"
                       "<max-execution-time>120</max-execution-time>"
                       "</default-script-limits></flex-config>\n")})

    # Error shapes from bad config files / chains.
    add("e01-config-missing", ["-load-config=nosuch.xml"],
        "missing config file")
    add("e02-config-second-missing",
        ["-load-config=" + flex_cfg, "-load-config=nosuch.xml"],
        "first loads, second missing")
    add("e03-config-unknown-var", ["-load-config=bad.xml"],
        "unknown variable in file",
        {"bad.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                     "<bogus>true</bogus></flex-config>\n")})
    add("e04-config-bad-bool", ["-load-config=badbool.xml"],
        "bad boolean in file",
        {"badbool.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                         "<debug>maybe</debug></compiler></flex-config>\n")})
    add("e05-config-wrong-root", ["-load-config=wrongroot.xml"],
        "wrong root element",
        {"wrongroot.xml": ("<?xml version=\"1.0\"?>\n<configuration>"
                           "<compiler><debug>true</debug></compiler>"
                           "</configuration>\n")})
    add("e06-config-empty", ["-load-config=empty.xml"], "empty file",
        {"empty.xml": ""})
    add("e07-config-not-xml", ["-load-config=Hello.as"],
        "source file as config")
    add("e08-config-is-dir", ["-load-config=somedir"], "directory",
        {"somedir/.keep": ""})
    add("e09-config-namespaced", ["-load-config=ns.xml"],
        "namespaced unknown element",
        {"ns.xml": ("<?xml version=\"1.0\"?>\n"
                    "<flex-config xmlns:foo=\"http://example.com\">"
                    "<foo:bar/></flex-config>\n")})
    add("e10-config-nested-load", ["-load-config=chain.xml"],
        "load-config element inside a file",
        {"chain.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                       "<debug>true</debug></compiler>"
                       "<load-config><filename>extra.xml</filename>"
                       "</load-config></flex-config>\n")})
    add("e11-config-bad-int", ["-load-config=badint.xml"],
        "bad integer in file",
        {"badint.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                        "<default-frame-rate>abc</default-frame-rate>"
                        "</flex-config>\n")})
    add("e12-config-bad-count", ["-load-config=badcount.xml"],
        "text under a named-arg list is UnexpectedCDATA",
        {"badcount.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                          "<default-size>100</default-size></flex-config>\n")})
    add("e13-config-bad-path", ["-load-config=badpath.xml"],
        "unopenable path element in file",
        {"badpath.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                         "<source-path><path-element>nosuchdir</path-element>"
                         "</source-path></compiler></flex-config>\n")})
    add("e14-config-bad-version", ["-load-config=badver.xml"],
        "bad version value in file",
        {"badver.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                        "<minimum-supported-version>xyz</minimum-supported-version>"
                        "</compiler></flex-config>\n")})
    add("e15-project-bad", [], "bad auto project file",
        {"Hello-config.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                              "<bogus>true</bogus></flex-config>\n")})
    add("e16-config-no-playerglobal", ["-load-config=mini.xml"],
        "config replacing defaults loses playerglobal",
        {"mini.xml": MINI_DEBUG})
    add("e17-air-configname", ["+configname=air"],
        "air config without AIR SDK")
    add("e18-airmobile-configname", ["+configname=airmobile"])
    add("e20-tokens-cdata", ["-load-config=" + flex_cfg, "-load-config=tok.xml"],
        "list var given bare text in a file",
        {"tok.xml": ("<?xml version=\"1.0\"?>\n<flex-config>"
                     "<compiler><theme>${flexlib}/themes/Spark/spark.css"
                     "</theme></compiler></flex-config>\n")})
    add("e19-config-bad-locale-file",
        ["-load-config=" + flex_cfg, "-load-config=badloc.xml"],
        "locale with missing bundle dir",
        {"badloc.xml": ("<?xml version=\"1.0\"?>\n<flex-config><compiler>"
                        "<locale><locale-element>xx_YY</locale-element>"
                        "</locale></compiler></flex-config>\n")})
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"wrote {n} config cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
