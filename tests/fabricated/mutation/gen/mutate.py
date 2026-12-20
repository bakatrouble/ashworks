#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Deterministic seeded mutation generator for the mutation corpus.

Reads small valid seeds (inline AS/MXML templates, small blessed-corpus
sources, a few sibling-agent inputs) and applies token-level and
structure-level mutations: delete/duplicate/swap/truncate, injected
unbalanced braces/quotes/tags, bad escapes, bad unicode, BOM variants,
CRLF/CR endings, deep nesting, huge identifiers/literals, empty files and
binary garbage. Each invalid input aims at one specific diagnostic or
recovery branch (recorded as `aim` in case.json).

Writes candidate cases to a staging dir (default $TMPDIR/mut-stage):
<stage>/<id>/ with source bytes + case.json. Selection happens in select.py.
Only the standard library is used. Seed: 20261206.
"""

from __future__ import annotations

import argparse
import os
import json
import random
import re
from pathlib import Path

import sys
sys.path.insert(0, str(Path(__file__).parent))
from common import (  # noqa: E402
    A1, A2, M1, WARN_SEED, as_filename, cid_to_class, corpus_seeds, fab_seeds,
)
ROOT = Path(__file__).resolve().parents[4]
SEED = 20261206
class Gen:
    def __init__(self, stage: Path) -> None:
        self.stage = stage
        self.rnd = random.Random(SEED)
        self.n = 0

    def emit(self, cid: str, files: dict[str, bytes], main: str,
             aim: str, seed: str, extra_args: list[str] | None = None) -> None:
        d = self.stage / cid
        d.mkdir(parents=True, exist_ok=True)
        for name, data in files.items():
            (d / name).write_bytes(data)
        meta = {"id": cid, "main": main,
                "extra_args": extra_args or [], "aim": aim, "seed": seed}
        (d / "case.json").write_text(json.dumps(meta, indent=1) + "\n")
        self.n += 1

    def text_as(self, cid: str, text: str, aim: str, seed: str,
                extra_args: list[str] | None = None) -> None:
        cls = cid_to_class(cid)
        body = text.replace("CLASS", cls)
        self.emit(cid, {cls + ".as": body.encode()}, cls + ".as", aim, seed,
                  extra_args)

    def raw_as(self, cid: str, data: bytes, aim: str, seed: str,
               name: str | None = None) -> None:
        nm = name or (cid_to_class(cid) + ".as")
        self.emit(cid, {nm: data}, nm, aim, seed)

    def mxml(self, cid: str, data: bytes, aim: str, seed: str) -> None:
        self.emit(cid, {"Main.mxml": data}, "Main.mxml", aim, seed)


def mut_trunc(data: bytes, frac: float) -> bytes:
    return data[:int(len(data) * frac)]


def mut_drop_line(text: str, rnd: random.Random) -> str:
    lines = text.split("\n")
    i = rnd.randrange(len(lines))
    del lines[i]
    return "\n".join(lines)


def mut_dup_line(text: str, rnd: random.Random) -> str:
    lines = text.split("\n")
    i = rnd.randrange(len(lines))
    lines.insert(i, lines[i])
    return "\n".join(lines)


def mut_swap_lines(text: str, rnd: random.Random) -> str:
    lines = text.split("\n")
    i = rnd.randrange(max(1, len(lines) - 1))
    lines[i], lines[i + 1] = lines[i + 1], lines[i]
    return "\n".join(lines)


def mut_inject(text: str, rnd: random.Random, token: str) -> str:
    b = text.encode()
    pos = rnd.randrange(len(b) + 1)
    return (b[:pos] + token.encode() + b[pos:]).decode(errors="replace")


def build(stage: Path) -> int:
    g = Gen(stage)
    rnd = g.rnd
    aseeds = [("inline-A1", None, A1), ("inline-A2", None, A2)]
    aseeds += [(f"corpus-{l}", n, t) for l, n, t in corpus_seeds("as", 2, 4096)]
    aseeds += [(l, n, t) for l, n, t in fab_seeds() if n.endswith(".as")][:1]
    mneed = [("inline-M1", M1)]
    mneed += [(f"corpus-{l}", t) for l, n, t in corpus_seeds("mxml", 2, 4096)]
    mneed += [(l, t) for l, n, t in fab_seeds() if n.endswith(".mxml")][:1]

    # --- full operator matrix on A1 ---
    base = A1
    for frac, tag in ((0.10, "10"), (0.25, "25"), (0.50, "50"), (0.75, "75"),
                      (0.90, "90"), (0.99, "99")):
        g.text_as(f"mu-as-trunc-{tag}", mut_trunc(base.encode(), frac).decode(),
                  f"truncated file at {tag}%: parser EOF recovery", "inline-A1")
    for tag, fn in (("drop", mut_drop_line), ("dup", mut_dup_line),
                    ("swap", mut_swap_lines)):
        g.text_as(f"mu-as-line-{tag}", fn(base, rnd),
                  f"{tag} a source line: token-stream resync", "inline-A1")
    for tag, tok in (("lbrace", "{"), ("rbrace", "}"), ("lparen", "("),
                     ("rparen", ")"), ("lbrack", "["), ("rbrack", "]"),
                     ("dquote", '"'), ("squote", "'")):
        g.text_as(f"mu-as-inject-{tag}", mut_inject(base, rnd, tok),
                  f"injected unbalanced {tok!r}: bracket/quote recovery",
                  "inline-A1")
    lines = base.split("\n")
    si = next(i for i, ln in enumerate(lines) if '"a\\tb' in ln)
    lines[si] = lines[si].replace('"', "", 1) if False else lines[si][:-1]
    g.text_as("mu-as-unclosed-str", "\n".join(lines),
              "string literal cut by newline: LineTerminator-in-string", "inline-A1")
    for tag, old, new in (("badesc-x", "\\t", "\\x"),
                          ("badesc-utrunc", "\\u00e9", "\\u00e"),
                          ("badesc-uzzz", "\\t", "\\uZZZZ"),
                          ("badesc-trail", '\\nc";', '\\nc\\";')):
        g.text_as(f"mu-as-{tag}", base.replace(old, new),
                  f"bad string escape {new!r}: lexer escape error", "inline-A1")
    g.text_as("mu-as-lone-surrogate",
              base.replace("caf\\u00e9", "caf\\uD800x"),
              "lone-surrogate escape in string: unicode error path", "inline-A1")
    raw = base.encode()
    pos = len(raw) // 2
    for tag, blob in (("byte-ff", b"\xff"), ("nul", b"\x00"),
                      ("overlong", b"\xc0\xaf")):
        g.raw_as(f"mu-as-{tag}", raw[:pos] + blob + raw[pos:],
                 f"raw invalid byte {blob!r} mid-file: decoder/lexer error",
                 "inline-A1")
    u8 = raw
    g.raw_as("mu-as-bom", b"\xef\xbb\xbf" + u8, "UTF-8 BOM: BOM skipping",
             "inline-A1")
    g.raw_as("mu-as-bom2", b"\xef\xbb\xbf\xef\xbb\xbf" + u8,
             "double UTF-8 BOM: repeated-BOM path", "inline-A1")
    g.raw_as("mu-as-utf16le", u8.decode().encode("utf-16"),
             "UTF-16 file with BOM: charset-detection error path", "inline-A1")
    g.raw_as("mu-as-utf16be", u8.decode().encode("utf-16-be"),
             "UTF-16BE without BOM: undecodable-source error", "inline-A1")
    g.raw_as("mu-as-crlf", u8.replace(b"\n", b"\r\n"),
             "CRLF line endings: line counting", "inline-A1")
    g.raw_as("mu-as-cronly", u8.replace(b"\n", b"\r"),
             "CR-only line endings: legacy line counting", "inline-A1")
    for tag, data in (("empty", b""), ("ws-only", b"   \n\t \n"),
                       ("comment-only", b"// nothing here\n"),
                       ("bom-only", b"\xef\xbb\xbf"),
                       ("one-brace", b"{"), ("one-quote", b'"'),
                       ("one-slash", b"/")):
        g.raw_as(f"mu-as-{tag}", data, f"{tag}: degenerate input", "inline-A1")
    coin = random.Random(SEED + 1).randbytes(160)
    g.raw_as("mu-as-binary", coin, "binary garbage: lexer resync storm",
             "none-random")
    g.raw_as("mu-as-halfbin", raw[:len(raw) // 2] + coin,
             "valid prefix + binary garbage: mid-stream lexer error", "inline-A1")
    deep_unbal = ("package {\npublic class DEEP {\npublic function f():void {\n"
                  + "if (true) {\n" * 200 + "}\n}\n}\n")
    g.text_as("mu-as-deep-unbal", deep_unbal,
              "200-deep unbalanced braces: nesting recovery", "synthetic")
    g.text_as("mu-as-deep-paren",
              A1.split("return", 1)[0] + "(" * 150 + "1" + ")" * 150
              + ";\n    }\n}\n}\n",
              "150-deep parens: expression nesting", "synthetic-A1-head")
    g.text_as("mu-as-huge-ident", base.replace("count", "v" * 20000, 1),
              "20k-char identifier: scanner buffer growth", "inline-A1")
    g.text_as("mu-as-huge-string", base.replace('"hi"', '"' + "z" * 100000 + '"'),
              "100k-char string literal: literal size path", "inline-A1")
    g.text_as("mu-as-huge-number", base.replace("count:int = 0", "count = " + "9" * 2000),
              "2000-digit number: numeric literal overflow", "inline-A1")
    g.text_as("mu-as-longline", "package {\npublic class LONG {\npublic function f():void {\nvar "
              + "q" * 5000 + " = ;\n}\n}\n}\n",
              "error at column ~5000: excerpt truncation", "synthetic")
    burst = "package {\npublic class BURST {\npublic function f():void {\n"
    burst += "".join(f"var x{i}@ = ;\n" for i in range(300)) + "}\n}\n}\n"
    g.text_as("mu-as-errburst", burst, "300 errors in one file: error-burst path",
              "synthetic")
    g.text_as("mu-as-rbrace-flood", base + "}" * 300,
              "300 stray closing braces: recovery loop", "inline-A1")
    g.text_as("mu-as-e4x-unbal", A2.replace('<root><item id="1">text</item></root>',
                                            "<root><item>text</a>"),
              "unbalanced E4X literal: XML-literal recovery", "inline-A2")
    g.text_as("mu-as-regex-unterm", A2.replace("/fo+(bar)?/gi", "/fo+(bar"),
              "unterminated regex: regex lexer error", "inline-A2")
    g.text_as("mu-as-meta-broken", A2.replace("[Bindable]", "[Bindable("),
              "broken metadata: annotation recovery", "inline-A2")
    g.text_as("mu-as-include-missing", A1.rstrip()[:-2]
              + 'include "no-such-file.as";\n}\n}\n',
              "missing include file: file-resolution diagnostic", "inline-A1")
    g.emit("mu-as-include-bad", {"MuAsIncludeBad.as": A1.replace(
        "CLASS", "MuAsIncludeBad").replace('return "hi";',
        'include "inc.as"; return "hi";').encode(),
        "inc.as": b"var broken @@@ = ;\n"},
        "MuAsIncludeBad.as", "error inside include: path display", "inline-A1")
    g.text_as("mu-as-tabcol", base.replace("    private var count",
                                           "\t\tprivate var count @"),
              "tabs before error token: column counting", "inline-A1")
    g.text_as("mu-as-unicol", base.replace('var s:String = "a',
                                           'var caf\u00e9:String = "a') + "",
              "multibyte char before error line: column mapping", "inline-A1")
    g.text_as("mu-as-warn-assign", WARN_SEED,
              "assign-in-if + == + empty block: warning paths",
              "warn-seed", ["-show-actionscript-warnings=true"])
    g.text_as("mu-as-warn-nostrict", A2.replace("var out:XMLList", "var out"),
              "untyped var under -strict=false: strict-off path",
              "inline-A2", ["-strict=false"])
    g.text_as("mu-as-nowarn", WARN_SEED, "warning seed with warnings off",
              "warn-seed", ["-show-actionscript-warnings=false"])
    g.text_as("mu-as-deprecated", A2, "valid rich seed, deprecation warnings on",
              "inline-A2", ["-show-deprecation-warnings=true"])

    # --- full operator matrix on M1 ---
    m = M1.encode()
    for frac, tag in ((0.25, "25"), (0.50, "50"), (0.75, "75"), (0.95, "95")):
        g.mxml(f"mu-mxml-trunc-{tag}", mut_trunc(m, frac),
               f"MXML truncated at {tag}%: tag-stack recovery", "inline-M1")
    g.mxml("mu-mxml-unclosed-tag", m.rstrip()[:-14] if m.rstrip().endswith(
        b"</s:Application>") else m[:-14],
        "missing root close tag: EOF recovery", "inline-M1")
    g.mxml("mu-mxml-mismatch", m.replace(b"</s:Button>", b"</s:Label>", 1),
           "mismatched close tag: nesting error", "inline-M1")
    g.mxml("mu-mxml-stray-close", m.replace(b"<s:VGroup>",
                                            b"</s:Button><s:VGroup>"),
           "stray close tag: resync", "inline-M1")
    for tag, old, new in (("amp-entity", b"Go {who}", b"Go &foo; {who}"),
                          ("amp-raw", b"Go {who}", b"Go & {who}"),
                          ("lt-raw", b"Go {who}", b"Go < {who}"),
                          ("nument-bad", b"Go {who}", b"Go &#; {who}"),
                          ("numhex-bad", b"Go {who}", b"Go &#xZZ; {who}")):
        g.mxml(f"mu-mxml-{tag}", m.replace(old, new),
               f"bad entity {new!r}: entity error", "inline-M1")
    g.mxml("mu-mxml-comment-open", m.replace(b"<s:VGroup>", b"<!-- dangling"),
           "unclosed comment: comment recovery", "inline-M1")
    g.mxml("mu-mxml-comment-badend",
           m.replace(b"<s:VGroup>", b"<!-- x ---><s:VGroup>"),
           "bad comment end --->: comment error", "inline-M1")
    g.mxml("mu-mxml-cdata-open",
           m.replace(b"<![CDATA[", b"<![CDATA[\n<![CDATA["),
           "nested CDATA open: CDATA recovery", "inline-M1")
    g.mxml("mu-mxml-pi", m.replace(b"<s:VGroup>", b"<?bogus ?><s:VGroup>"),
           "processing instruction: PI path", "inline-M1")
    g.mxml("mu-mxml-attr-noquote",
           m.replace(b'label="Go {who}"', b"label=Go"),
           "unquoted attribute: attr recovery", "inline-M1")
    g.mxml("mu-mxml-attr-dup",
           m.replace(b'<s:Button id="b"', b'<s:Button id="b" id="c"'),
           "duplicate attribute: dup-attr error", "inline-M1")
    g.mxml("mu-mxml-attr-lt",
           m.replace(b'label="Go {who}"', b'label="a<b"'),
           "raw < in attribute: attr lexer error", "inline-M1")
    g.mxml("mu-mxml-attr-unclosed",
           m.replace(b'label="Go {who}"', b'label="Go {who}'),
           "unclosed attribute quote: quote recovery", "inline-M1")
    for tag, old, new in (("bind-open", b"{who}", b"{who"),
                          ("bind-extra", b'"{title} {who}"', b'"{title}} {who}"'),
                          ("bind-nest", b"{title}", b"{a{b}}"),
                          ("bind-semi", b"{title}", b"{;}"),
                          ("bind-empty", b"{title}", b"{}"),
                          ("bind-expr-err", b"{title}", b"{1+}"),
                          ("bind-garbage", b"{title}", b"{unknown!!!}")):
        g.mxml(f"mu-mxml-{tag}", m.replace(old, new),
               f"binding {new!r}: binding-expression recovery", "inline-M1")
    g.mxml("mu-mxml-script-err",
           m.replace(b"var n:int = 1 + 2;", b"var n:int = 1 + ;"),
           "AS error in Script CDATA: MxmlLogAdapter remap", "inline-M1")
    g.mxml("mu-mxml-script-tabs",
           m.replace(b"    var n:int", b"\t\tvar n:int @"),
           "tabs before Script error: remapped columns", "inline-M1")
    g.mxml("mu-mxml-bad-ns",
           m.replace(b"http://ns.adobe.com/mxml/2009", b"http://bogus/ns"),
           "bad MXML namespace URI: ns error", "inline-M1")
    g.mxml("mu-mxml-unknown-prefix",
           m.replace(b"<s:Label", b"<zz:Label"),
           "unknown tag prefix: prefix error", "inline-M1")
    g.mxml("mu-mxml-no-xmlns",
           re.sub(rb'\sxmlns:\w+="[^"]*"', b"", m),
           "missing namespaces: ns recovery", "inline-M1")
    g.raw_as("mu-mxml-binary", coin, "binary garbage .mxml: MXML lexer storm",
             "none-random", "Main.mxml")
    for tag, data in (("empty", b""), ("ws-only", b"  \n  "),
                       ("prolog-only", b'<?xml version="1.0"?>\n')):
        g.emit(f"mu-mxml-{tag}", {"Main.mxml": data}, "Main.mxml",
               f"MXML {tag}: degenerate input", "none")
    g.mxml("mu-mxml-utf16le", M1.encode("utf-16"),
           "UTF-16 MXML: XML charset error", "inline-M1")
    g.mxml("mu-mxml-cronly", m.replace(b"\n", b"\r"),
           "CR-only MXML: line counting", "inline-M1")
    deep_m = ('<?xml version="1.0"?>\n<s:Application '
              'xmlns:s="library://ns.adobe.com/flex/spark">\n'
              + "<s:Group>\n" * 250 + "</s:Application>\n")
    g.mxml("mu-mxml-deep", deep_m.encode(),
           "250-deep unbalanced groups: nesting recovery", "synthetic")
    sibs = ('<?xml version="1.0"?>\n<s:Application '
            'xmlns:s="library://ns.adobe.com/flex/spark">\n'
            + "".join(f'<s:Button badattr{i}="v{i}"/>\n' for i in range(300))
            + "</s:Application>\n")
    g.mxml("mu-mxml-errburst", sibs.encode(), "300 bad attrs: error burst",
           "synthetic")
    g.mxml("mu-mxml-huge-attr", m.replace(b'label="Go {who}"',
                                          b'label="' + b"x" * 50000 + b'"'),
           "50k-char attribute: attr size path", "inline-M1")
    pos = len(m) // 2
    g.mxml("mu-mxml-nul", m[:pos] + b"\x00" + m[pos:],
           "NUL byte mid-MXML: decoder error", "inline-M1")
    g.mxml("mu-mxml-badutf8", m[:pos] + b"\xff" + m[pos:],
           "invalid UTF-8 byte: decoder error", "inline-M1")
    g.mxml("mu-mxml-style-open",
           m.replace(b"<s:VGroup>", b"<fx:Style>.a { color: red;\n<s:VGroup>"),
           "unclosed Style block: style recovery", "inline-M1")

    # --- subset matrix on corpus + sibling seeds ---
    for label, fname, text in aseeds[2:]:
        cid = "mu-asz-" + re.sub(r"[^a-z0-9]+", "-", label.lower()).strip("-")
        data = text.encode()
        g.raw_as(cid + "-trunc50", mut_trunc(data, 0.5),
                 "corpus/sibling AS truncated: EOF recovery", label, fname)
        t2 = mut_inject(text, rnd, "}")
        cls = as_filename(cid, text, cid_to_class(cid + "x") + ".as")
        g.emit(cid + "-inject", {cls: t2.replace("CLASS", cid_to_class(cid)).encode()},
               cls, "corpus/sibling AS injected brace", label)
    for label, text in mneed[1:]:
        cid = "mu-mxmlz-" + re.sub(r"[^a-z0-9]+", "-", label.lower()).strip("-")
        data = text.encode()
        g.mxml(cid + "-trunc50", mut_trunc(data, 0.5),
               "corpus/sibling MXML truncated", label)
        g.mxml(cid + "-mismatch",
               data.replace(b"</", b"</zz-BOGUS-", 1),
               "corpus/sibling MXML bad close tag", label)
    print(f"generated {g.n} candidates in {stage}")
    return g.n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stage", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "mut-stage"))
    args = ap.parse_args()
    stage = Path(args.stage)
    if stage.exists():
        for p in sorted(stage.iterdir()):
            if p.is_dir():
                import shutil
                shutil.rmtree(p)
    stage.mkdir(parents=True, exist_ok=True)
    build(stage)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())