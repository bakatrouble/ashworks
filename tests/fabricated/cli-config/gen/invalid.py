#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate invalid cli-config cases: one diagnostic per case.

Each case aims at a distinct ConfigurationException / usage error from the
command-line and config-commit paths: unknown options, missing values,
wrong arities, bad scalars, repeated single-set options, += misuse, bad
-defines, file targets, RSL/license inputs, and the -as3/-es/-strict
validation in ToolsConfiguration. Only the standard library is used.

Usage: uv run --script invalid.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402

OUT = "-output=output.swf"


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

    # Unknown options and abbreviations.
    add("x01-unknown", ["-no-such-option"], "unknown variable")
    add("x02-unknown-prefix", ["-compil"], "bad abbreviation")
    add("x03-unknown-mid", ["-compiler.stri"], "bad dotted abbrev")
    add("x04-unknown-group", ["-compiler"], "group without leaf")
    add("x05-debug-password", ["-compiler.debug-password=secret"],
        "removed option name")
    add("x06-directory", ["-directory=true"], "compc-only option")

    # Missing values / wrong arity.
    add("x07-output-missing", ["-output"], "output needs a value",
        None, "Hello.as", True)
    add("x08-define-missing", ["-define"], "define needs 2 args")
    add("x09-define-one", ["-define=CONFIG::a"], "define one arg")
    add("x10-size-one", ["-default-size=100"], "size needs 2")
    add("x11-size-three", ["-default-size=100,200,300"], "size got 3")
    add("x12-limits-one", ["-default-script-limits=1000"])
    add("x13-locale-bare", ["-compiler.locale"],
        "bare list option eats the filespec")
    add("x14-load-config-bare", ["-load-config"],
        "bare load-config eats the filespec")

    # Bad scalar values.
    add("x15-debug-maybe", ["-compiler.debug=maybe"], "bad boolean")
    add("x16-swfver-abc", ["-swf-version=abc"], "bad integer")
    add("x17-bgcolor-word", ["-default-background-color=red"],
        "bad hex integer")
    add("x18-framerate-abc", ["-default-frame-rate=abc"], "bad integer")
    add("x19-player-oor", ["-target-player=99.99.99"],
        "unresolvable player version")
    add("x20-min-ver-bad", ["-compiler.minimum-supported-version=abc"])
    add("x21-mxml-compat-bad",
        ["-compiler.mxml.compatibility-version=9.9.9"])
    add("x22-mxml-min-bad",
        ["-compiler.mxml.minimum-supported-version=2.0.1x"])

    # Repeated single-set options.
    add("x23-debug-twice",
        ["-compiler.debug=true", "-compiler.debug=false"])
    add("x24-output-twice", ["-o=output.swf"],
        "output set twice via alias", None, "Hello.as", True)
    add("x25-locale-plus-equals",
        ["-locale=en_US", "-locale+=ja_JP"],
        "locale set then appended")

    # Filespec problems.
    add("x26-no-target", [OUT], "no target file", None, None, True)
    add("x27-missing-target", ["NoSuch.as"], "target not on disk")
    add("x28-two-sources", ["Hello.as", "Hello.as"], "only one source")
    add("x29-target-is-dir", ["somedir"], "directory as target",
        {"somedir/.keep": ""})

    # Unopenable path inputs.
    add("x30-namespace-manifest",
        ["-compiler.namespaces.namespace=foo,bar"], "bad manifest")
    add("x31-services-missing", ["-compiler.services=nosuch.xml"])
    add("x32-theme-missing", ["-compiler.theme=nosuch.css"])
    add("x33-source-missing",
        ["-compiler.source-path=nosuchdir"], "bad source path")
    add("x34-source-append-missing",
        ["-compiler.source-path=.", "-compiler.source-path+=nosuchdir"])
    add("x35-lib-missing", ["-compiler.library-path=nosuch.swc"])
    add("x36-extern-missing",
        ["-compiler.external-library-path=nosuch.swc"])
    add("x37-include-lib-missing",
        ["-compiler.include-libraries=nosuch.swc"])
    add("x38-rsl-path-missing",
        ["-runtime-shared-library-path=a.swc,b.swf"])
    add("x39-frame-bad-class",
        ["-frames.frame=label,NoSuchClass"], "bad frame class")
    add("x40-includes-bad", ["-includes=NoSuchClass"])
    add("x41-projector-bare", ["-projector"],
        "bare projector eats filespec")

    # -as3/-es/-strict validation.
    add("x42-as3-off", ["-as3=false"], "both as3 and es false")
    add("x43-es-on", ["-es=true"], "both as3 and es true")
    add("x44-es-strict-warn",
        ["-as3=false", "-es=true", "-strict=true"],
        "es+strict warning path")

    # Misc config-value errors.
    add("x45-tools-locale", ["-tools-locale=xx"], "locale unavailable")
    add("x46-encoding-bad",
        ["-compiler.actionscript-file-encoding=BADENC"])
    add("x47-translation-bad",
        ["-compiler.translation-format=nosuch.Class"],
        "bad translation class")
    add("x48-rsl-nodigest",
        ["-runtime-shared-library-path=rsl-lib.swc,http://e.com/a.swf"],
        "unsigned RSL needs digest",
        {"rsl-lib.swc": "not-a-swc"})
    add("x49-sigs-abs-dir",
        ["-compiler.keep-generated-signatures=true",
         "-compiler.signature-directory=/tmp/opencode/cli-sigs-x49"],
        "absolute signature dir")
    add("x50-dump-to-dir", ["-dump-config=somedir"],
        "dump-config onto a directory", {"somedir/.keep": ""})
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} invalid cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
