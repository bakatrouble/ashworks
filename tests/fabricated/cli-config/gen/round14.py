#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate config-corpus round 14 candidates (FLEX-46).

Targets the reachable-but-uncovered lines left after rounds 1-13 in
flex2.compiler.config / flex2.compiler.common: ConfigurationBuffer
token substitution (processValues UNKNOWN_TOKEN / MISSING_DELIMITER /
RECURSION_LIMIT), FileConfigurator `append` attribute semantics,
duplicate-variable IllegalMultipleSet, named-argument assembly edge
shapes, buildArgList type decoding (case/hex/octal/overflow/long),
version-variable validation, and config-relative path resolution
(FileConfigurator.getFilePath / ConfigurationPathResolver). Only the
standard library is used.

Usage: uv run --script round14.py --out <staging-dir> --flex-home <path>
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

    def overlay(cid: str, xml_text: str, note: str, extra: dict | None = None,
                pre: list[str] | None = None) -> None:
        files = {"mini.xml": xml_text}
        if extra:
            files.update(extra)
        args = list(pre or []) + ["-load-config=" + flex_cfg,
                                  "-load-config=mini.xml"]
        add(cid, args, note, files)

    # --- token substitution (ConfigurationBuffer.processValues) ---
    overlay("g01-token-unknown",
            cfg("<compiler><library-path><path-element>"
                "${nosuchtoken}/x.swc</path-element></library-path>"
                "</compiler>"),
            "unknown ${token} in library-path")
    overlay("g02-token-unclosed",
            cfg("<compiler><library-path><path-element>"
                "${flexlib/x.swc</path-element></library-path>"
                "</compiler>"),
            "unclosed ${ in library-path")
    overlay("g03-token-recursive",
            cfg("<compiler><library-path><path-element>"
                "${mytok}/x.swc</path-element></library-path>"
                "</compiler>"),
            "self-referential +token recursion limit",
            pre=["+mytok=${mytok}"])
    add("g04-token-define-cli",
        ["-compiler.define=FOO,${nosuchtok}"], "unknown token in CLI define value")
    overlay("g05-token-java-home",
            cfg("<compiler><library-path><path-element>"
                "${java.home}/x.swc</path-element></library-path>"
                "</compiler>"),
            "System.getProperty token fallback")
    overlay("g06-token-custom-ok",
            cfg("<compiler><library-path append=\"true\"><path-element>"
                "${mytok}</path-element></library-path></compiler>"),
            "custom +token expands in file library-path",
            {"libs/.keep": ""}, pre=["+mytok=libs"])

    # --- append attribute (FileConfigurator.startElement:256-272) ---
    overlay("g10-append-locale-true",
            cfg("<compiler><locale append=\"true\">"
                "<locale-element>en_US</locale-element></locale>"
                "</compiler>"),
            "locale append=true keeps defaults")
    overlay("g11-append-libpath-true",
            cfg("<compiler><library-path append=\"true\">"
                "<path-element>libs</path-element></library-path>"
                "</compiler>"),
            "library-path append=true", {"libs/.keep": ""})
    overlay("g12-append-bad-value",
            cfg("<compiler><locale append=\"yes\">"
                "<locale-element>en_US</locale-element></locale>"
                "</compiler>"),
            "append=yes is BadAppendValue")
    overlay("g13-append-uppercase",
            cfg("<compiler><locale append=\"TRUE\">"
                "<locale-element>en_US</locale-element></locale>"
                "</compiler>"),
            "append=TRUE accepted (equalsIgnoreCase)")
    overlay("g14-append-scalar-twice",
            cfg("<compiler><debug append=\"true\">true</debug>"
                "<debug append=\"true\">false</debug></compiler>"),
            "append=true still IllegalMultipleSet for scalars")

    # --- duplicate variables (ConfigurationBuffer.storeValue) ---
    overlay("g15-dup-scalar-same-file",
            cfg("<compiler><debug>true</debug><debug>false</debug>"
                "</compiler>"),
            "same scalar twice in one file")
    overlay("g16-dup-list-same-file",
            cfg("<compiler><locale><locale-element>en_US</locale-element>"
                "</locale><locale><locale-element>en_US</locale-element>"
                "</locale></compiler>"),
            "list var twice in one file (allowMultiple)")
    overlay("g17-dup-compiler-block",
            cfg("<compiler><debug>true</debug></compiler>"
                "<compiler><strict>false</strict></compiler>"),
            "two compiler blocks, disjoint vars")

    # --- named-argument assembly (FileConfigurator.setVar:414-464) ---
    overlay("g20-size-missing-height",
            cfg("<default-size><width>800</width></default-size>"),
            "default-size missing height -> arg count")
    overlay("g21-size-dup-width",
            cfg("<default-size><width>800</width><width>900</width>"
                "<height>600</height></default-size>"),
            "duplicate named arg -> positional UnexpectedArgument")
    overlay("g22-size-reversed",
            cfg("<default-size><height>600</height><width>800</width>"
                "</default-size>"),
            "named args out of order reorder by name")
    overlay("g23-size-empty",
            cfg("<default-size/>"),
            "empty named-arg element -> IncorrectArgumentCount 0")
    overlay("g24-limits-missing-recursion",
            cfg("<default-script-limits>"
                "<max-execution-time>120</max-execution-time>"
                "</default-script-limits>"),
            "first expected arg missing -> MissingArgument")
    overlay("g25-limits-reversed",
            cfg("<default-script-limits>"
                "<max-execution-time>120</max-execution-time>"
                "<max-recursion-depth>2000</max-recursion-depth>"
                "</default-script-limits>"),
            "script limits named args reversed")
    overlay("g26-size-bogus-child",
            cfg("<default-size><width>800</width><bogus>1</bogus>"
                "</default-size>"),
            "second expected arg missing -> MissingArgument")

    # --- type decoding (ConfigurationBuffer.buildArgList) ---
    overlay("g30-bool-uppercase-true",
            cfg("<compiler><debug>TRUE</debug></compiler>"),
            "TRUE accepted (Java lowercases before compare)")
    overlay("g31-bool-mixed-case",
            cfg("<compiler><debug>True</debug></compiler>"),
            "True accepted by reference")
    overlay("g32-int-hex",
            cfg("<default-frame-rate>0x18</default-frame-rate>"),
            "Integer.decode hex frame rate")
    overlay("g33-int-octal",
            cfg("<default-frame-rate>010</default-frame-rate>"),
            "Integer.decode octal frame rate")
    overlay("g34-int-overflow",
            cfg("<default-frame-rate>99999999999999999999"
                "</default-frame-rate>"),
            "integer overflow -> TypeMismatch")
    overlay("g35-bench-filter-bad-file",
            cfg("<benchmark-time-filter>abc</benchmark-time-filter>"),
            "bad long in file -> TypeMismatch LONG")
    overlay("g36-bench-filter-file",
            cfg("<benchmark-time-filter>5</benchmark-time-filter>"),
            "valid long top-level var from file")
    add("g37-bench-filter-cli-bad",
        ["-benchmark-time-filter=abc"], "bad long on CLI")
    overlay("g38-frame-rate-file",
            cfg("<default-frame-rate>30</default-frame-rate>"),
            "frame rate from file")

    # --- version variables ---
    overlay("g40-target-player-major",
            cfg("<target-player>11</target-player>"),
            "major-only target-player")
    overlay("g41-target-player-vprefix",
            cfg("<target-player>v11.1</target-player>"),
            "v-prefixed target-player")
    overlay("g42-swf-version-bad",
            cfg("<swf-version>abc</swf-version>"),
            "bad swf-version")
    overlay("g43-min-supported-valid",
            cfg("<compiler><minimum-supported-version>3.0"
                "</minimum-supported-version></compiler>"),
            "valid minimum-supported-version from file")
    add("g44-target-player-cli-bad",
        ["-target-player=abc"], "bad target-player on CLI")

    # --- encoding / theme / css setters ---
    overlay("g45-encoding-bad-file",
            cfg("<compiler><actionscript-file-encoding>UTF-99"
                "</actionscript-file-encoding></compiler>"),
            "unknown encoding name in file")
    overlay("g46-theme-missing-file",
            cfg("<compiler><theme><filename>nosuch.css</filename>"
                "</theme></compiler>"),
            "theme file missing -> CannotOpen")
    overlay("g47-defaults-css-url-missing",
            cfg("<compiler><defaults-css-url>nosuch.css"
                "</defaults-css-url></compiler>"),
            "defaults-css-url missing file")
    overlay("g48-defaults-css-files-missing",
            cfg("<compiler><defaults-css-files>"
                "<filename>nosuch.css</filename>"
                "</defaults-css-files></compiler>"),
            "defaults-css-files missing file")
    overlay("g49-context-root-file",
            cfg("<compiler><context-root>nosuchroot</context-root>"
                "</compiler>"),
            "context-root without leading slash from file")

    # --- config-relative path resolution ---
    add("g55-sourcepath-config-relative",
        ["-load-config=" + flex_cfg, "-load-config=cfg/mini.xml"],
        "source-path resolves beside the config file",
        {"cfg/mini.xml": cfg("<compiler><source-path>"
                             "<path-element>src</path-element>"
                             "</source-path></compiler>"),
         "cfg/src/.keep": ""})
    add("g56-sourcepath-cwd-relative",
        ["-load-config=" + flex_cfg, "-load-config=cfg/mini.xml"],
        "source-path exists in cwd, not beside config",
        {"cfg/mini.xml": cfg("<compiler><source-path>"
                             "<path-element>src</path-element>"
                             "</source-path></compiler>"),
         "src/.keep": ""})
    add("g57-librarypath-config-relative",
        ["-load-config=" + flex_cfg, "-load-config=cfg/mini.xml"],
        "library-path resolves beside the config file",
        {"cfg/mini.xml": cfg("<compiler><library-path>"
                             "<path-element>libs</path-element>"
                             "</library-path></compiler>"),
         "cfg/libs/.keep": ""})
    add("g58-librarypath-missing-file",
        ["-load-config=" + flex_cfg, "-load-config=mini.xml"],
        "library-path entry missing",
        {"mini.xml": cfg("<compiler><library-path>"
                         "<path-element>nosuchdir</path-element>"
                         "</library-path></compiler>")})
    overlay("g59-external-lib-missing",
            cfg("<compiler><external-library-path><path-element>"
                "nosuch.swc</path-element></external-library-path>"
                "</compiler>"),
            "external-library-path entry missing")

    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    args = ap.parse_args()
    n = emit(Path(args.out), args.flex_home)
    print(f"round14: wrote {n} cases to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
