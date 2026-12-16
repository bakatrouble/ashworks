"""Emit deterministic candidate i18n cases to a scratch directory.

Valid cases compile a tiny spark MXML app whose `@Resource` lookup
pulls one `.properties` bundle through `-source-path=locale/{locale}`
(the staging the mxml area's `v23-at-resource` case proves matches the
port end to end). Invalid cases use a minimal AS main carrying
`[ResourceBundle("MyBundle")]` metadata, which fails during the
bundle parse before any linking. Help cases are bare invocations.
"""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import pathlib
import sys

MXML = """<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <s:Label text="@Resource(bundle='MyBundle', key='greeting')"/>
</s:Application>
"""

MAIN_AS = """package {
 public class Main {
  [ResourceBundle("MyBundle")]
  public function Main() {}
 }
}
"""

BASE_ARGV = ["-locale=en_US", "-source-path=locale/{locale}"]


def mxml(props, argv=(), extra=None, bundle="MyBundle"):
    files = {"Main.mxml": MXML,
             f"locale/en_US/{bundle}.properties": props}
    if extra:
        files.update(extra)
    return files, "Main.mxml", [*BASE_ARGV, *argv]


def asmain(props, argv=(), extra=None, bundle="MyBundle"):
    files = {"Main.as": MAIN_AS,
             f"locale/en_US/{bundle}.properties": props}
    if extra:
        files.update(extra)
    return files, "Main.as", [*BASE_ARGV, *argv]


def valid():
    out = {}

    def add(name, res):
        out[name] = res

    add("simple", mxml("greeting=Hello\nfarewell=Bye\n"))
    add("many", mxml("".join(f"key{i}=Value {i}\n" for i in range(16))
                    + "greeting=Hello\n"))
    add("seps", mxml("greeting: Hello\nfarewell Bye\ntabbed\tTabbed\n"
                     "spaced :  padded  \n"))
    add("comments", mxml("# hash comment\n! bang comment\n"
                         "   # indented comment\ngreeting=Hello\n\n"
                         "farewell=Bye # not a comment\n"))
    add("escapes", mxml("greeting=Tab\\tNL\\nCR\\rFF\\fBS\\\\Q\\\"SQ\\'\n"
                        "uni=\\u00e9\\u0041 end\n"))
    add("keyescapes", mxml("greeting=Hello\nmy\\ key=v1\n"
                           "key\\:colon=v2\nkey\\=eq=v3\n"))
    add("continuation", mxml("greeting=one\\\n   two\nfarewell=Bye\\\n\tTom\n"))
    add("contcomment", mxml("greeting=one\\\n#still value\nfarewell=Bye\n"))
    add("dupkey", mxml("greeting=First\ngreeting=Second\nfarewell=Bye\n"))
    add("bareempty", mxml("bare\ngreeting=\n=orphan\nbare2   \nspaced= x\n"))
    # The referenced class is already linked via the app's s:Label, so
    # the link report stays identical whether or not the bundle's
    # ClassReference dep is harvested (a not-otherwise-linked class
    # such as mx.controls.Button exposed a port linker over-inclusion
    # of skin/accessibility scripts; see docs/workflow/fabricated-i18n.md).
    add("classref", mxml('greeting=ClassReference("spark.components.Label")\n'
                         'nullref=ClassReference(null)\nplain=x\n'))
    add("classref2", mxml('greeting=ClassReference("spark.components.Application")\n'
                          'other=ClassReference("mx.core.UIComponent")\n'))
    add("utf8", mxml("greeting=Café — こんにちは\nfarewell=Au revoir\n"))
    add("bom", mxml(b"\xef\xbb\xbfgreeting=Hello\nfarewell=Bye\n"))
    add("crlf", mxml(b"greeting=Hello\r\nfarewell=Bye\r\n"))
    add("cronly", mxml(b"greeting=Hello\rfarewell=Bye\r"))
    add("literalff", mxml(b"greeting=A\x0cB\nfarewell=Bye\n"))
    add("trailingws", mxml("greeting=Hello   \nfarewell=Bye\t\n"))
    add("leadingesc", mxml("greeting=\\ leading space\nfarewell=\\#hash\n"))
    add("formatstr", mxml("greeting=Hello {0}, ${amount} $${literal}\n"))
    add("dblbscont", mxml("greeting=Hello\npath=C:\\\\\nother=swallowed\n"))
    add("resourcehack", mxml("greeting=Hello\n", ["-compiler.resource-hack=true"]))
    add("compat30", mxml('greeting: Hello "quoted"\n',
                         ["-compiler.mxml.compatibility-version=3.0.0"]))
    add("toolsen", mxml("greeting=Hello\n", ["-tools-locale=en_US"]))
    add("toolsja", mxml("greeting=Hello\n", ["-tools-locale=ja_JP"]))
    add("toolsde", mxml("greeting=Hello\n", ["-tools-locale=de_DE"]))
    add("toolsfrlang", mxml("greeting=Hello\n", ["-tools-locale=fr"]))
    add("twolocales", ({"Main.mxml": MXML,
                        "locale/en_US/MyBundle.properties": "greeting=Hello\n",
                        "locale/ja_JP/MyBundle.properties": "greeting=Kon\n"},
                       "Main.mxml",
                       ["-locale=en_US,ja_JP", "-source-path=locale/{locale}"]))
    add("missinglocale", ({"Main.mxml": MXML,
                           "locale/en_US/MyBundle.properties": "greeting=Hello\n"},
                          "Main.mxml",
                          ["-locale=en_US,ja_JP", "-source-path=locale/{locale}"]))
    add("unknownlocale", ({"Main.mxml": MXML,
                           "locale/xx_YY/MyBundle.properties": "greeting=Hello\n"},
                          "Main.mxml",
                          ["-locale=xx_YY", "-source-path=locale/{locale}"]))
    add("include1", mxml("greeting=Hello\n", ["-include-resource-bundles=MyBundle"]))
    add("include2", ({"Main.mxml": MXML,
                      "locale/en_US/MyBundle.properties": "greeting=Hello\n",
                      "locale/en_US/Other.properties": "title=Other\n"},
                     "Main.mxml",
                     [*BASE_ARGV, "-include-resource-bundles=MyBundle",
                      "-include-resource-bundles=Other"]))
    add("subpkg", ({"Main.mxml": MXML.replace("MyBundle", "sub.MyBundle"),
                    "locale/en_US/sub/MyBundle.properties": "greeting=Hello\n"},
                   "Main.mxml", list(BASE_ARGV)))
    add("dashlocaleeq", mxml("greeting=Hello\n",
                             ["-compiler.locale=en_US"]))
    add("keepgen", mxml("greeting=Hello\n", ["-keep-generated-actionscript=true"]))
    add("emptybundle", mxml("# nothing here\n"))
    add("onlycomments", mxml("# c1\n! c2\n\n   \n"))
    add("badutf8", mxml(b"greeting=Bad \xff bytes\nfarewell=Bye\n"))
    # Round 2: bare resource-module compiles (no target; the
    # `I18nUtils.getGeneratedResourceModule` codegen path) run through
    # the plain reference binary without injected flags, like the
    # cli-config area's bare cases.
    add("resmodule", ({"locale/en_US/MyBundle.properties": "greeting=Hello\nfarewell=Bye\n"},
                      None,
                      ["-include-resource-bundles=MyBundle", "-locale=en_US",
                       "-source-path=locale/{locale}", "-output=output.swf",
                       "-link-report=link-report.xml"]))
    add("resmodulebad", ({"locale/en_US/MyBundle.properties": "greeting=Hello\n"},
                         None,
                         ["-include-resource-bundles=Nope", "-locale=en_US",
                          "-source-path=locale/{locale}"]))
    add("asbundle", ({"Main.mxml": MXML,
                      "locale/en_US/MyBundle.as":
                          "package {\n import mx.resources.ResourceBundle;\n"
                          " public class MyBundle extends ResourceBundle {\n"
                          "  public function MyBundle() { super(\"en_US\", \"MyBundle\"); }\n"
                          "  override protected function getContent():Object\n"
                          "  { return {greeting: \"Hello\"}; }\n }\n}\n"},
                     "Main.mxml", list(BASE_ARGV)))
    add("emptylocale", ({"Main.mxml": MXML}, "Main.mxml",
                        ["-locale=", "-source-path=locale/{locale}"]))
    add("rootbundle", ({"Main.mxml": MXML,
                        "locale/MyBundle.properties": "greeting=Hello\n"},
                       "Main.mxml",
                       ["-locale=en_US", "-source-path=locale"]))
    return out


def invalid():
    out = {}

    def add(name, res):
        out[name] = res

    add("classref-unquoted", asmain("greeting=ClassReference(mx.controls.Button)\n"))
    add("classref-numeric", asmain("greeting=ClassReference(123)\n"))
    add("classref-empty", asmain("greeting=ClassReference()\n"))
    add("classref-noclose", asmain('greeting=ClassReference("mx.controls.Button"\n'))
    add("classref-emptystr", asmain('greeting=ClassReference("")\n'))
    add("classref-spaces", asmain('greeting=ClassReference( "mx.controls.Button" )\n'))
    add("malformed-u", asmain("greeting=Bad \\u12G4 end\n"))
    add("malformed-u2", asmain("greeting=Bad \\u12G4 \\uZZZZ end\n"))
    add("malformed-key", asmain("bad\\u12G4key=v\ngreeting=Hello\n"))
    add("trunc-u", asmain("greeting=Bad \\u12\n"))
    add("trunc-u-key", asmain("bad\\u12=v\ngreeting=Hello\n"))
    add("embed-missing", asmain('greeting=Embed(source="nope.txt", '
                                'mimeType="application/octet-stream")\n'))
    add("embed-posmissing", asmain('greeting=Embed("nope.txt")\n'))
    add("embed-nosource", asmain('greeting=Embed(mimeType="text/plain")\n'))
    add("embed-empty", asmain("greeting=Embed()\n"))
    add("embed-ok-invalid", asmain('greeting=Embed(source="a.txt", '
                                   'mimeType="application/octet-stream")\n',
                                   extra={"locale/en_US/a.txt": "hi\n"}))
    add("missing-bundle", ({"Main.as": MAIN_AS,
                            "locale/en_US/Other.properties": "x=1\n"},
                           "Main.as", list(BASE_ARGV)))
    add("missing-dir", ({"Main.as": MAIN_AS}, "Main.as", list(BASE_ARGV)))
    add("direct-props", ({"locale/en_US/MyBundle.properties": "greeting=Hello\n"},
                         "locale/en_US/MyBundle.properties", list(BASE_ARGV)))
    add("toolslocale-xx", asmain("greeting=Hello\n", ["-tools-locale=xx"]))
    add("toolslocale-xxxy", asmain("greeting=Hello\n", ["-tools-locale=xx_YY"]))
    add("classref-toolsde", asmain("greeting=ClassReference(mx.controls.Button)\n",
                                   ["-tools-locale=de"]))
    add("badversion", asmain("greeting=Hello\n",
                             ["-compiler.mxml.compatibility-version=2.0.1"]))
    return out


def helpcases():
    out = {}
    for name, argv in [
        ("locale", ["-help", "locale"]),
        ("toolslocale", ["-help", "tools-locale"]),
        ("internationalization", ["-help", "internationalization"]),
        ("resource", ["-help", "resource"]),
        ("fr-locale", ["-tools-locale=fr", "-help", "locale"]),
    ]:
        out[name] = ({"Main.as": MAIN_AS}, None, argv)
    return out


def emit(out_dir: pathlib.Path) -> list[dict]:
    cands: list[dict] = []

    def add(cid, res):
        files, main, argv = res
        d = out_dir / cid
        d.mkdir(parents=True, exist_ok=True)
        for rel, val in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(val if isinstance(val, bytes) else val.encode())
        cands.append({"id": cid, "main": main, "argv": argv})

    for name, res in valid().items():
        add(f"i18n-v-{name}-00", res)
    for name, res in invalid().items():
        add(f"i18n-i-{name}-00", res)
    for name, res in helpcases().items():
        add(f"i18n-h-{name}-00", res)
    (out_dir / "manifest.json").write_text(json.dumps(cands, indent=1) + "\n")
    print("emitted %d candidates to %s" % (len(cands), out_dir))
    return cands


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    emit(pathlib.Path(args.out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
