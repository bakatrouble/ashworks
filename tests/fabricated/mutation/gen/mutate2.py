#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Round-2 targeted mutations: doc-comment emission (-compiler.doc),
ParseException probes (valid XML hostile to the MXML grammar), binding and
fragment diagnostics (CodeFragmentLogAdapter/SourceCodeBuffer), lexer-state
probes, varied-error bursts and error-position edges.

Appends candidates to the same staging dir as mutate.py. Stdlib only.
"""

from __future__ import annotations

import argparse
import os
import random
from pathlib import Path

import sys
sys.path.insert(0, str(Path(__file__).parent))
from common import A2, M1  # noqa: E402
from mutate import Gen, SEED, build  # noqa: E402

DOC_MEGA = """package {
/** Package-adjacent class doc: summary line.
 *  Longer description with <b>bold</b> and unclosed <i>italic.
 *  Inline code {@code var x:int = 1;} and a link {@link String#length}.
 *  Bad link {@link NoSuchClass#nope} and unclosed {@code oops.
 *  <pre>var y = 2;
 *  trace(y);</pre>
 *  A table: <table><tr><td>a</td></tr></table>
 *  Stray tag @unknownTag and multi caf\u00e9 \u4e2d\u6587 text.
 *  @see flash.utils.getTimer
 *  @example Example: <listing>var z = 3;</listing>
 *  @default "hi"
 */
[Bindable]
public class CLASS {
    /** Field doc.
     *  @default 42
     *  @inspectable
     */
    public var count:int = 42;
    /** Getter doc.
     *  @return the name
     */
    public function get label():String { return "x"; }
    /** Setter doc.
     *  @param v the value
     */
    public function set label(v:String):void {}
    /** Method doc.
     *  @param input the input @param dup duplicate param tag
     *  @return an XMLList or null
     *  @private
     *  @throws Error never
     *  {@inheritDoc}
     *  @copy String#length
     *  @eventType flash.events.Event.CHANGE
     */
    public function go(input:String):XMLList { return null; }
    /**
     */
    public function emptyDoc():void {}
    /**one-liner*/
    public function oneLiner():void {}
}
}
"""

LEX_TMPL = """package {
public class CLS {
    public function run():String {
        PROBE
        return "ok";
    }
}
}
"""

LEX_PROBES = [
    ("hex-bad", "var v:* = 0xZZ;"), ("hex-ok", "var v:* = 0x1F + 0XAB;"),
    ("num-2dots", "var v:Number = 1.2.3;"), ("num-lead-dot", "var v:Number = .5;"),
    ("num-trail-dot", "var v:Number = 5.;"), ("num-exp-huge", "var v:Number = 1e999;"),
    ("num-oct", "var v:* = 0999;"), ("dollar", "var $x:int = 1;"),
    ("dollar-mid", "var a$b:int = 2;"), ("ushr-assign", "var v:int = 8 >>>= 1;"),
    ("regex-div", "var v:* = a/b/g;"), ("html-open", "<!-- comment"),
    ("html-close", "var v:int = 1; -->"), ("shebang", "#!/usr/bin/env foo"),
    ("e4x-filter", "var v:* = x.(cond);"), ("e4x-desc", "var v:* = x..y;"),
    ("e4x-attr", "var v:* = x.@y;"), ("e4x-wild", "var v:* = x.*;"),
    ("scope-bad", "var v:* = a::;"), ("use-ns-bad", "use namespace;"),
    ("ns-decl-bad", "namespace;"), ("each-typo", "for eachx (var i in [1]) {}"),
    ("catch-noparam", "try {} catch {}"), ("lone-finally", "finally {}"),
    ("label-break", "lbl: for (;;) { break lbl; }"),
    ("arrow", "var f:* = (x) => x;"),
]

BIND_TMPL = M1.replace(
    '<s:VGroup><s:Button id="b" label="Go {who}" click="go()"/>'
    '<s:Label text="{title} {who}"/></s:VGroup>', "BODY")


def build2(stage: Path) -> int:
    g = Gen(stage)
    rnd = random.Random(SEED + 2)
    before = g.n
    g.text_as("mu-doc-mega", DOC_MEGA, "mega doc comments: emit() all tags",
              "doc-mega", ["-compiler.doc=true"])
    g.text_as("mu-doc-mega-nodoc", DOC_MEGA, "mega doc without flag: control",
              "doc-mega")
    g.text_as("mu-doc-err", DOC_MEGA.replace("return null;", "return null + ;"),
              "doc comments plus syntax error: emit on error", "doc-mega",
              ["-compiler.doc=true"])
    g.raw_as("mu-doc-crlf", DOC_MEGA.replace("CLASS", "MuDocCrlf")
             .replace("\n", "\r\n").encode(), "CRLF doc file: emit line map",
             "doc-mega")
    # valid-XML probes hostile to the MXML grammar
    g.mxml("mu-pex-text", M1.replace("<s:VGroup>", "hello <s:VGroup>").encode(),
           "text at app level: grammar violation?", "inline-M1")
    g.mxml("mu-pex-cdata", M1.replace("<s:VGroup>",
                                      "<![CDATA[raw]]><s:VGroup>").encode(),
           "CDATA at app level", "inline-M1")
    g.mxml("mu-pex-doctype", M1.replace("?>", "?>\n<!DOCTYPE r [<!ENTITY x \"y\">]>", 1).encode(),
           "DOCTYPE with entity: scanner path", "inline-M1")
    g.mxml("mu-pex-entity-use",
           M1.replace("Go {who}", "Go &x; {who}").replace(
               "?>", "?>\n<!DOCTYPE r [<!ENTITY x \"why\">]>", 1).encode(),
           "custom entity use: entity expansion", "inline-M1")
    g.mxml("mu-pex-xmllang", M1.replace("<s:VGroup", '<s:VGroup xml:space="preserve"').encode(),
           "xml:space attribute: builtin attr", "inline-M1")
    deep = ('<?xml version="1.0"?>\n<s:Application '
            'xmlns:s="library://ns.adobe.com/flex/spark">\n'
            + "<s:Group>\n" * 60 + "<s:Button/>\n" + "</s:Group>\n" * 60
            + "</s:Application>\n")
    g.mxml("mu-pex-deep60", deep.encode(), "60-deep valid nesting: recursion",
           "synthetic")
    g.mxml("mu-pex-halo", M1.replace(
        'xmlns:s="library://ns.adobe.com/flex/spark"',
        'xmlns:mx="http://www.adobe.com/2006/mxml"').replace(
        "<s:Application", "<mx:Application").replace(
        "</s:Application>", "</mx:Application>").replace(
        "<s:VGroup>", "<mx:VBox>").replace("</s:VGroup>", "</mx:VBox>").replace(
        "<s:Button", "<mx:Button").replace("<s:Label", "<mx:Label").encode(),
        "2006 halo namespace: MXML-1 check path", "inline-M1")
    g.mxml("mu-pex-nument", M1.replace("Go {who}", "Go &#65;&#x42;").encode(),
           "numeric char refs: char expansion", "inline-M1")
    # binding / fragment diagnostics
    for tag, body in (
            ("handler-open", '<s:Button id="b" label="x" click="foo("/>'),
            ("handler-brace", '<s:Button id="b" label="x" click="}"/>'),
            ("bind-space", '<s:Label text="{a b}"/>'),
            ("bind-assign-bad", '<s:Label text="{x=}"/>'),
            ("bind-attr-at", '<s:Label text="{@a}"/>'),
            ("bind-twoway-bad", '<s:TextInput text="@{x y}"/>'),
            ("bind-twice", '<s:Label text="{1+}"/><s:Label text="{1+}"/>'),
            ("bind-tab", '<s:Label text="{\ttitle\t}"/>'),
            ("bind-newline", '<s:Label text="{ti\ntle}"/>')):
        g.mxml(f"mu-bind-{tag}", BIND_TMPL.replace("BODY", body).encode(),
               f"binding fragment {tag}: CodeFragmentLogAdapter", "bind-tmpl")
    states = M1.replace("</s:Application>",
                        '<s:states><s:State name="a"/><s:State name="b"/></s:states>\n'
                        '<s:Button id="sb" label="x" label.a="{1+}"/>\n</s:Application>')
    g.mxml("mu-bind-state", states.encode(),
           "state-specific bad binding: extras map path", "inline-M1-states")
    head, _, tail = M1.partition("<fx:Script><![CDATA[")
    _, _, rest = tail.partition("]]></fx:Script>")
    g.emit("mu-script-src",
           {"Main.mxml": (head + '<fx:Script source="inc.as"/>\n' + rest).encode(),
            "inc.as": b"public broken fragment @@@\n"},
           "Main.mxml", "Script source= with error: script-source path",
           "inline-M1")
    # lexer probes
    for tag, probe in LEX_PROBES:
        body = LEX_TMPL.replace("CLS", "MuLx" + "".join(p.capitalize() for p in tag.split("-")))
        g.text_as(f"mu-lx-{tag}", body.replace("PROBE", probe),
                  f"lexer probe {probe!r}", "lex-tmpl")
    # varied-error burst: one file, many different error kinds
    kinds = ["@@@", "}", "{", "var 123 = 1;", "function ( {}", '"unclosed',
             "'unclosed", "/* unclosed", "123abc;", "0x;", "#", "\\", "?.",
             "..", "::", "=>", "**", "`", "var x:;", "class {}",
             "interface {", "package foo;", "import ;", "[1,;",
             "(1;", "{a:1,};", "x ? y;", "new ;", "delete ;",
             "return return;", "case 1:", "default default;",
             "extends extends;", "implements implements;", "/*/",
             "\x00", "var \x01x = 1;", "0b2;", "1__2;", "\u2028",
             "var \u00e9x = ;", "</as>", "<![CDATA["]
    burst = ("package {\npublic class MuBurst {\npublic function f():void {\n"
             + "".join(f"{k}\n" for k in kinds) + "}\n}\n}\n")
    g.text_as("mu-burst-varied", burst, "45 varied errors: recovery breadth",
              "synthetic")
    burst2 = "package {\n" + "".join(f"{k}\n" for k in kinds[:20])
    g.text_as("mu-burst-toplevel", burst2,
              "20 errors at package level: top-level recovery", "synthetic")
    # error-position edges
    g.raw_as("mu-pos-first", b"@package {\n}\n", "error at (1,1): origin edge",
             "synthetic")
    g.raw_as("mu-pos-eof", b"package {\npublic class X {\nvoid f( ",
             "truncated mid-token at EOF, no newline", "synthetic-X")
    g.raw_as("mu-pos-far", b"\n" * 5000 + b"var @bad = 1;\n",
             "error at line 5001: far line map", "synthetic")
    print(f"round2 added {g.n - before} candidates")
    return g.n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stage", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "mut-stage"))
    args = ap.parse_args()
    stage = Path(args.stage)
    build(stage)
    build2(stage)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())