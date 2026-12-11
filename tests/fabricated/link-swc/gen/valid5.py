"""Round-5 valid link-swc builders (styles, halo, icons, versions, fonts)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid as V
import valid3 as V3

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


@reg("mx-style2")
def b_mx_style2(rng):
    n = rng.randrange(1000)
    bg = "#%06X" % rng.randrange(0x1000000)
    main = (f"""<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark"
               styleName="myRoot{n}">
  <fx:Style>
    .myRoot{n} {{ backgroundColor: {bg}; color: #00FF00; }}
  </fx:Style>
  <s:Label text="styled{n}"/>
</s:Application>
""")
    return ({"App.mxml": main}, "App.mxml", [], "mxmlc", {})


@reg("mx-haloapp")
def b_mx_haloapp(rng):
    n = rng.randrange(1000)
    main = (f"""<?xml version="1.0" encoding="utf-8"?>
<mx:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:mx="library://ns.adobe.com/flex/mx">
  <mx:Label text="halo{n}"/>
</mx:Application>
""")
    return ({"HaloApp.mxml": main}, "HaloApp.mxml", [], "mxmlc", {})


@reg("c-icon")
def b_c_icon(rng):
    v = rng.randrange(100)
    return ({"com/ico/Iconed.as": (
                "package com.ico {\n [IconFile(\"icon.png\")]\n"
                " public class Iconed {\n  public function Iconed() {}\n }\n}\n"),
             "com/ico/icon.png": "ASSET:icon.png"},
            "", ["-source-path=.", "-include-classes=com.ico.Iconed",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("c-minver")
def b_c_minver(rng):
    v = rng.randrange(100)
    ver = ["3.0.0", "4.0.0"][rng.randrange(2)]
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 f"-compiler.minimum-supported-version={ver}",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("mx-accessible")
def b_mx_accessible(rng):
    return ({"App.mxml": V3.app_mxml(rng)}, "App.mxml",
            ["-compiler.accessible=true"], "mxmlc", {})


@reg("externs-font")
def b_externs_font(rng):
    script = ("""[Embed(source="font.ttf", fontName="MxFont",
         mimeType="application/x-font-truetype",
         unicodeRange="U+0020-007E")]
    public static var MxFontCls:Class;""")
    main = V3.app_mxml(rng, script=script,
                       body="<s:Label text=\"f\" fontFamily=\"MxFont\"/>")
    return ({"App.mxml": main, "font.ttf": "ASSET:font.ttf"},
            "App.mxml", ["-externs=MxFont"], "mxmlc", {})


@reg("swfmeta2")
def b_swfmeta2(rng):
    wp = 50 + rng.randrange(50)
    hp = 50 + rng.randrange(50)
    bad = rng.randrange(2) == 0
    rec = "abc" if bad else str(100 + rng.randrange(900))
    main = ("package {\n [SWF(widthPercent=\"%d\", heightPercent=\"%d\", "
            "scriptRecursionLimit=\"%s\", scriptTimeLimit=\"15\", "
            "pageTitle=\"Kurumi App\")]\n"
            " public class SwfMetaApp {\n"
            "  public function SwfMetaApp() { trace(\"m\"); }\n }\n}\n"
            % (wp, hp, rec))
    return ({"SwfMetaApp.as": main}, "SwfMetaApp.as", [], "mxmlc", {})


@reg("lib-alias")
def b_lib_alias(rng):
    return ({"Main.as": V.MAIN_AS, "libs/libA.swc": "SWC:libA"},
            "Main.as",
            ["-compiler.library-path+=libs/libA.swc",
             "-compiler.library-path+=libs/../libs/libA.swc"],
            "mxmlc", {})
