#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Deterministic invalid-MXML case generator for the mxml fabrication area.

Each case aims at one distinct Grammar.jj or MXML compiler diagnostic
(ParseException, ScannerError, InterfaceCompiler.*, AbstractBuilder.*,
XMLBuilder/VectorBuilder errors, state errors). Every case still records a
fingerprint (exit code plus normalized stderr); cases that unexpectedly
compile are reported by the runner and re-triaged.

Usage: uv run --script mxml_neg_gen.py --out <cases-root>
Only the standard library is used.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from mxml_common import DOT_PNG  # noqa: E402

MX_MXNS = "library://ns.adobe.com/flex/mx"
FX = "http://ns.adobe.com/mxml/2009"
S = "library://ns.adobe.com/flex/spark"

PRE = '<?xml version="1.0" encoding="utf-8"?>\n'


def doc(body: str, root: str = "s:Application", extra_ns: str = "") -> str:
    return (
        f"{PRE}<{root} xmlns:fx='{FX}' xmlns:s='{S}' xmlns:mx='{MX_MXNS}'{extra_ns}>\n"
        f"{body}</{root}>\n"
    )


def case(root: Path, cid: str, files: dict[str, str | bytes], note: str,
         main: str = "Main.mxml", extra_args: list[str] | None = None) -> None:
    d = root / cid
    d.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        dest = d / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(text, bytes):
            dest.write_bytes(text)
        else:
            dest.write_text(text, encoding="utf-8")
    (d / "case.json").write_text(
        json.dumps({"id": cid, "main": main, "extra_args": extra_args or [],
                    "note": note}, indent=1),
        encoding="utf-8",
    )


from neg_round2 import build_invalid_b  # noqa: E402


def build_invalid_a() -> list:
    c: list = []

    c.append(("e01-unclosed-tag",
              {"Main.mxml": doc("    <s:Button id='b1' label='x'>\n")},
              "ParseException/MissingEndTag: unclosed element"))
    c.append(("e02-bad-char",
              {"Main.mxml": doc("    <s:Button id='b1' label='a < b'/>\n")},
              "InvalidCharacterOrMarkup: raw < in attribute"))
    c.append(("e03-wrong-ns",
              {"Main.mxml": PRE + "<s:Application xmlns:s='http://wrong/ns'>\n</s:Application>\n"},
              "WrongMXMLNamespace"))
    c.append(("e04-bad-id",
              {"Main.mxml": doc("    <s:Button id='9lives' label='x'/>\n")},
              "InvalidIdentifier: id not an AS identifier"))
    c.append(("e05-dup-id",
              {"Main.mxml": doc("    <s:Button id='same' label='a'/>\n    <s:Button id='same' label='b'/>\n")},
              "IdentifierUsedMoreThanOnce"))
    c.append(("e06-unknown-tag",
              {"Main.mxml": doc("    <s:NoSuchComponent id='b1'/>\n")},
              "unknown component in spark namespace"))
    c.append(("e07-unknown-ns",
              {"Main.mxml": doc("    <nope:Button id='b1'/>", extra_ns=" xmlns:nope='http://no/such/ns'")},
              "unknownNamespace"))
    c.append(("e08-unknown-attr",
              {"Main.mxml": doc("    <s:Button id='b1' noSuchProp='1'/>\n")},
              "unreachable/unknown property"))
    c.append(("e09-readonly-prop",
              {"Main.mxml": doc("    <s:Button id='b1' numChildren='3'/>\n")},
              "PropertyReadOnly"))
    c.append(("e10-bad-enum",
              {"Main.mxml": doc("    <s:Button id='b1' labelPlacement='sideways-up'/>\n")},
              "InvalidEnumerationValue"))
    c.append(("e11-bad-number",
              {"Main.mxml": doc("    <s:Button id='b1' width='wide'/>\n")},
              "InvalidTextForType Number"))
    c.append(("e12-bad-percent",
              {"Main.mxml": doc("    <s:Button id='b1' width='12%%%'/> \n".replace("%%%", "%%x"))},
              "InvalidPercentage"))
    c.append(("e13-two-xml-roots",
              {"Main.mxml": doc("    <fx:Declarations>\n        <fx:XML id='x'><a/><b/></fx:XML>\n"
                                "    </fx:Declarations>\n    <s:Button id='b1' label='x'/>\n")},
              "XMLBuilder.OnlyOneRootTag"))
    c.append(("e14-empty-xml",
              {"Main.mxml": doc("    <fx:Declarations>\n        <fx:XML id='x'></fx:XML>\n"
                                "    </fx:Declarations>\n    <s:Button id='b1' label='x'/>\n")},
              "XMLBuilder.RequireXMLContent"))
    c.append(("e15-vector-no-type",
              {"Main.mxml": doc("    <fx:Declarations>\n        <fx:Vector id='v'><fx:String>a</fx:String></fx:Vector>\n"
                                "    </fx:Declarations>\n    <s:Button id='b1' label='x'/>\n")},
              "VectorTypeRequired"))
    c.append(("e16-vector-bad-child",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:Vector type='String' id='v'><s:Button label='x'/></fx:Vector>\n"
                                "    </fx:Declarations>\n    <s:Button id='b1' label='x'/>\n")},
              "VectorBuilder.ElementNotSupported"))
    c.append(("e17-vector-fixed-binding",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:Vector type='String' id='v' fixed='{true}'/>\n"
                                "    </fx:Declarations>\n    <s:Button id='b1' label='x'/>\n")},
              "BindingNotAllowed on fixed"))
    c.append(("e18-state-no-name",
              {"Main.mxml": doc("    <s:states><s:State/></s:states>\n    <s:Button id='b1' label='x'/>\n")},
              "StateNameRequired"))
    c.append(("e19-unknown-state-ref",
              {"Main.mxml": doc("    <s:Button id='b1' label='x' includeIn='ghost'/>\n")},
              "unknown state reference"))
    c.append(("e20-multiple-initializers",
              {"Main.mxml": doc("    <s:Button id='b1' label='a'><s:label>b</s:label></s:Button>\n")},
              "MultiplePropertyInitializerError"))
    c.append(("e21-bad-binding-expr",
              {"Main.mxml": doc("    <fx:Script><![CDATA[\n            [Bindable] public var a:int = 1;\n"
                                "        ]]></fx:Script>\n    <s:Button id='b1' label='{a + }'/>\n")},
              "binding expression syntax error"))
    c.append(("e22-unclosed-binding",
              {"Main.mxml": doc("    <s:Button id='b1' label='{{oops}}'/>\n")},
              "double-brace binding rejected"))
    c.append(("e23-twoway-on-effect",
              {"Main.mxml": doc("    <fx:Declarations>\n        <s:Fade id='f' duration='100'/>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x' showEffect='@{f}'/>\n")},
              "TwoWayBindingNotAllowed / InvalidTwoWayBinding"))
    c.append(("e24-at-unknown-fn",
              {"Main.mxml": doc("    <s:Button id='b1' label=\"@Nope('x')\"/>\n")},
              "UnrecognizedAtFunction"))
    c.append(("e25-at-clear",
              {"Main.mxml": doc("    <s:Button id='b1' label=\"@Clear()\"/>\n")},
              "AtClearNotAllowed on plain property"))
    c.append(("e26-embed-missing",
              {"Main.mxml": doc("    <s:BitmapImage id='img' source=\"@Embed(source='ghost.png')\"/>\n")},
              "TypeNotEmbeddable / unable to resolve embed"))
    c.append(("e27-embed-bad-mime",
              {"Main.mxml": doc("    <s:BitmapImage id='img' source=\"@Embed(source='Main.mxml', "
                                "mimeType='image/png')\"/>\n")},
              "embed transcoding failure"))
    c.append(("e28-style-unknown",
              {"Main.mxml": doc("    <s:Button id='b1' noSuchStyle='3'/>\n".replace("noSuchStyle", "noSuchStyle"))},
              "StyleUnreachable"))
    c.append(("e29-dup-style-init",
              {"Main.mxml": doc("    <s:Button id='b1' color='#111111'>\n"
                                "        <s:color>#222222</s:color>\n    </s:Button>\n")},
              "MultipleStyleInitializerError"))
    c.append(("e29b-dup-effect-init",
              {"Main.mxml": doc("    <s:Button id='b1' showEffect='myFade'>\n"
                                "        <s:showEffect>myFade</s:showEffect>\n    </s:Button>\n"
                                "    <fx:Declarations><s:Fade id='myFade' duration='100'/></fx:Declarations>\n")},
              "MultipleEffectInitializerError"))
    c.append(("e30-baseclass-missing",
              {"Main.mxml": (
                  f"{PRE}<comp:Ghost xmlns:fx='{FX}' xmlns:comp='http://example.com/ghost'>\n"
                  "</comp:Ghost>\n"),
               "manifest.xml": (
                   "<?xml version='1.0'?>\n<component-manifest>\n"
                   "    <component id='Ghost' class='NoSuch.Missing'/>\n</component-manifest>\n")},
              "BaseClassNotFound",
              "Main.mxml", ["-namespace", "http://example.com/ghost", "manifest.xml", "--"]))
    c.append(("e30x-state-children",
              {"Main.mxml": doc("    <s:states>\n        <s:State name='x'>\n"
                                "            <s:Button label='nope'/>\n"
                                "        </s:State>\n    </s:states>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "InvalidOverrideDeclaration",
              "Main.mxml", []))
    c.append(("e31-inline-bad-root",
              {"Main.mxml": doc("    <s:List id='l1'>\n        <s:itemRenderer><fx:Component>\n"
                                "                <s:ItemRenderer/>\n"
                                "                <s:ItemRenderer/>\n"
                                "            </fx:Component></s:itemRenderer>\n    </s:List>\n")},
              "inline component with two roots"))
    c.append(("e32-classname-bad",
              {"Main.mxml": doc("    <s:List id='l1'>\n        <s:itemRenderer><fx:Component className='9Bad'>\n"
                                "                <s:ItemRenderer/>\n"
                                "            </fx:Component></s:itemRenderer>\n    </s:List>\n")},
              "ClassNameInvalidActionScriptIdentifier"))
    c.append(("e32b-classname-dup",
              {"Main.mxml": doc("    <s:List id='l1'>\n        <s:itemRenderer><fx:Component className='Dup'>\n"
                                "                <s:ItemRenderer/>\n"
                                "            </fx:Component></s:itemRenderer>\n    </s:List>\n"
                                "    <s:List id='l2'>\n        <s:itemRenderer><fx:Component className='Dup'>\n"
                                "                <s:ItemRenderer/>\n"
                                "            </fx:Component></s:itemRenderer>\n    </s:List>\n")},
              "ClassNameSpecifiedMoreThanOnce"))
    c.append(("e32c-bad-filename",
              {"9bad.mxml": doc("    <s:Button id='b1' label='x'/>\n")},
              "InvalidComponentName",
              "9bad.mxml", []))
    c.append(("e33-pi-lead-space",
              {"Main.mxml": " <?xml version='1.0'?>\n" + doc("    <s:Button id='b1' label='x'/>\n")},
              "WhitespaceBeforePI"))
    c.append(("e34-text-after-root",
              {"Main.mxml": doc("    <s:Button id='b1' label='x'/>\n") + "trailing junk\n"},
              "InvalidMarkupAfterRootElement"))
    c.append(("e35-empty-handler",
              {"Main.mxml": doc("    <s:Button id='b1' label='x' click=''/>\n")},
              "EventHandlerEmpty warning"))
    c.append(("e36-event-unknown",
              {"Main.mxml": doc("    <s:Button id='b1' label='x' noSuchEvent='doIt()'/>\n")},
              "EventTypeUnavailable"))
    c.append(("e37-assign-mismatch",
              {"Main.mxml": doc("    <fx:Script><![CDATA[\n            [Bindable] public var n:int = 1;\n"
                                "        ]]></fx:Script>\n"
                                "    <s:Button id='b1' width='{n}' labelWidth='{n}'/>\n"
                                "    <mx:DataGrid id='dg' dataProvider='{n}'/>\n")},
              "TypeNotAssignableToLType"))
    c.append(("e38-single-rvalue",
              {"Main.mxml": doc("    <s:Button id='b1' label='x'>\n"
                                "        <s:width><s:Label text='y'/></s:width>\n"
                                "    </s:Button>\n")},
              "SingleRValueNotTargetTypeOrTargetElementType"))
    c.append(("e39-resource-missing-args",
              {"Main.mxml": doc("    <s:Button id='b1' label=\"@Resource()\"/>\n")},
              "AtResource NoResourceParams"))
    c.append(("e40-definition-dup",
              {"Main.mxml": doc("    <fx:Library>\n        <fx:Definition>\n"
                                "            <s:Button label='nameless'/>\n"
                                "        </fx:Definition>\n"
                                "    </fx:Library>\n    <s:Button id='b1' label='x'/>\n")},
              "Definition without a name"))
    return c

def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True, help="cases root (tests/fabricated/mxml/cases)")
    args = ap.parse_args()
    root = Path(args.out)
    for item in build_invalid_a() + build_invalid_b():
        cid, files, note = item[0], item[1], item[2]
        main_name = item[3] if len(item) > 3 else "Main.mxml"
        extra = item[4] if len(item) > 4 else []
        case(root, cid, files, note, main_name, extra)
    a = len(build_invalid_a())
    b = len(build_invalid_b())
    print(f"wrote {a + b} invalid cases to {root} (a={a} b={b})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
