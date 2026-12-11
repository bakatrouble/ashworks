#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Invalid fabricated-mxml cases, part 2: scanner, externals, states (e41+)."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from mxml_common import DOT_PNG, FX, MX_MXNS, S  # noqa: E402

PRE = '<?xml version="1.0" encoding="utf-8"?>\n'


def doc(body: str, root: str = "s:Application", extra_ns: str = "") -> str:
    return (
        f"{PRE}<{root} xmlns:fx='{FX}' xmlns:s='{S}' xmlns:mx='{MX_MXNS}'{extra_ns}>\n"
        f"{body}</{root}>\n"
    )


def build_invalid_b() -> list:
    c: list = []

    c.append(("e41-unclosed-cdata",
              {"Main.mxml": doc("    <fx:Script><![CDATA[\n            var a:int = 1;\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "unclosed CDATA / scanner error",
              "Main.mxml", []))
    c.append(("e42-qualified-attr",
              {"Main.mxml": doc("    <s:Button id='b1' label='x' s:nope='1'/>\n")},
              "qualified attribute in component namespace",
              "Main.mxml", []))
    c.append(("e43-conflicting-reparent",
              {"Main.mxml": doc(
                  "    <s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\n"
                  "    <s:Group id='g1'><s:Button id='moving' label='m' includeIn='a'/></s:Group>\n"
                  "    <s:Group id='g2' includeIn='b'><fx:Reparent target='moving' includeIn='b'/></s:Group>\n"
                  "    <s:Group id='g3' includeIn='b'><fx:Reparent target='moving' includeIn='b'/></s:Group>\n")},
              "ConflictingReparentTags",
              "Main.mxml", []))
    c.append(("e44-basedon-ghost",
              {"Main.mxml": doc(
                  "    <s:states><s:State name='x' basedOn='ghost'/></s:states>\n"
                  "    <s:Button id='b1' label='x'/>\n")},
              "basedOn unknown state",
              "Main.mxml", []))
    c.append(("e45-default-prop-mismatch",
              {"Main.mxml": doc("    <s:Label id='l1'><s:Button label='x'/></s:Label>\n")},
              "TypeNotAssignableToDefaultProperty",
              "Main.mxml", []))
    c.append(("e46-percent-proxy",
              {"Main.mxml": doc("    <s:BitmapImage id='img' alpha='50%'/>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "PercentagesNotAllowed probe",
              "Main.mxml", []))
    c.append(("e47-invalid-reparent-state",
              {"Main.mxml": doc(
                  "    <s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\n"
                  "    <s:Group id='g1'><s:Button id='moving' label='m'/></s:Group>\n"
                  "    <s:Group id='g2' includeIn='b'><fx:Reparent target='moving' includeIn='b'/></s:Group>\n")},
              "InvalidReparentState",
              "Main.mxml", []))
    c.append(("e48-unclosed-comment",
              {"Main.mxml": doc("    <!-- dangling comment\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "unclosed XML comment",
              "Main.mxml", []))
    c.append(("e49-wrong-lang-ns",
              {"Main.mxml": (
                  f"{PRE}<s:Application xmlns:fx='http://www.adobe.com/2006/mxml' "
                  f"xmlns:s='{S}'>\n    <s:Button id='b1' label='x'/>\n</s:Application>\n")},
              "2006 namespace as language namespace",
              "Main.mxml", []))
    c.append(("e50-xml-source-broken",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:XML id='x' source='broken.xml'/>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x'/>\n"),
               "broken.xml": "<root><a><b></root>\n"},
              "external XML ScannerError",
              "Main.mxml", []))
    c.append(("e51-xml-source-unclosed",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:XML id='y' source='unclosed.xml'/>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x'/>\n"),
               "unclosed.xml": "<root><a>text\n"},
              "external XML ParseException",
              "Main.mxml", []))
    c.append(("e52-rpc-outside-decl",
              {"Main.mxml": doc("    <mx:HTTPService id='hs' url='http://localhost/x'/>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "RPC component outside Declarations",
              "Main.mxml", []))
    c.append(("e53-script-as-errors",
              {"Main.mxml": doc("    <fx:Script><![CDATA[\n"
                                "                var bad:int = 'notanint';\n"
                                "                callingUndefinedFunction(1, 2);\n"
                                "            ]]></fx:Script>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "AS errors inside Script",
              "Main.mxml", []))
    c.append(("e54-dual-lang-ns",
              {"Main.mxml": (
                  f"{PRE}<s:Application xmlns:fx='{FX}' xmlns:s='{S}' "
                  "xmlns:old='http://www.adobe.com/2006/mxml'>\n"
                  "    <s:Button id='b1' label='x'/>\n</s:Application>\n")},
              "two language namespaces declared",
              "Main.mxml", []))
    c.append(("e55-raw-ampersand",
              {"Main.mxml": doc("    <s:Button id='b1' label='fish & chips'/>\n")},
              "unescaped ampersand",
              "Main.mxml", []))
    c.append(("e56-undefined-bindings",
              {"Main.mxml": doc("    <s:Button id='b1' label='{noSuchVar}'/>\n"
                                "    <s:Label id='l1' text='{alsoMissing.foo(1)}'/>\n")},
              "bindings to undefined identifiers",
              "Main.mxml", []))
    c.append(("e57-binding-in-includein",
              {"Main.mxml": doc("    <s:Button id='b1' label='x' includeIn='{which}'/>\n")},
              "binding in includeIn",
              "Main.mxml", []))
    c.append(("e58-two-default-children",
              {"Main.mxml": doc("    <s:Label id='l1'><s:Button label='a'/><s:Button label='b'/></s:Label>\n")},
              "two children for non-multiple default property",
              "Main.mxml", []))
    c.append(("e59-excluded-style",
              {"Main.mxml": doc("    <s:Button id='b1' label='x' textAlign='center'/>\n")},
              "theme-excluded style",
              "Main.mxml", []))
    nul_doc = (doc("    <s:Button id='b1' label='x'/>\n")
               .replace("label='x'", "label='x\x01y'"))
    c.append(("e60-nul-byte",
              {"Main.mxml": nul_doc.encode("utf-8")},
              "raw control byte in attribute",
              "Main.mxml", []))
    c.append(("e61-vector-multi-bad",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:Vector type='int' id='v'>"
                                "<fx:String>a</fx:String><fx:String>b</fx:String></fx:Vector>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "multiple Vector children of wrong type",
              "Main.mxml", []))
    c.append(("e62-trailing-lt",
              {"Main.mxml": doc("    <s:Button id='b1' label='x'/>\n") + "<"},
              "stray markup at EOF",
              "Main.mxml", []))
    c.append(("e64-embed-on-string",
              {"Main.mxml": doc("    <s:Button id='b1' label=\"@Embed(source='dot.png')\"/>\n"),
               "dot.png": DOT_PNG},
              "Embed initializer for a String property",
              "Main.mxml", []))
    c.append(("e65-primitive-in-halo",
              {"Main.mxml": (
                  f"{PRE}<mx:Application xmlns:fx='{FX}' xmlns:mx='{MX_MXNS}' layout='absolute'>\n"
                  "    <mx:Canvas id='cv' width='200' height='100'>\n"
                  "        <s:Rect xmlns:s='library://ns.adobe.com/flex/spark' width='50' height='50'/>\n"
                  "    </mx:Canvas>\n</mx:Application>\n")},
              "spark primitive directly in a halo container",
              "Main.mxml", []))
    c.append(("e66-missing-external-xml",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:XML id='x' source='missing.xml'/>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "external XML file not found",
              "Main.mxml", []))
    c.append(("e67-vector-bad-elemtype",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:Vector type='Nope.Missing' id='v'/>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "Vector with unresolvable element type",
              "Main.mxml", []))
    c.append(("e68-embed-on-number",
              {"Main.mxml": doc("    <s:Button id='b1' width=\"@Embed(source='dot.png')\"/>\n"),
               "dot.png": DOT_PNG},
              "Embed initializer for a Number property",
              "Main.mxml", []))
    c.append(("e70-dup-width-children",
              {"Main.mxml": doc("    <s:Button id='b1' label='x'>"
                                "<s:width>5</s:width><s:width>6</s:width></s:Button>\n")},
              "two child initializers for a non-multiple property",
              "Main.mxml", []))
    c.append(("e71-xml-source-dir",
              {"Main.mxml": doc("    <fx:Declarations>\n"
                                "        <fx:XML id='x' source='.'/>\n"
                                "    </fx:Declarations>\n"
                                "    <s:Button id='b1' label='x'/>\n")},
              "external XML source is a directory",
              "Main.mxml", []))
    return c
