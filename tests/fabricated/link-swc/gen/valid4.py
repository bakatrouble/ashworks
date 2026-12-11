"""Round-4 valid link-swc builders: RSL urls, styles, dpi, loader odds."""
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


@reg("mx-rsl-urls")
def b_mx_rsl_urls(rng):
    n = rng.randrange(100)
    return ({"App.mxml": V3.app_mxml(rng)}, "App.mxml",
            ["-runtime-shared-libraries="
             f"http://cdn{n}.example.com/a.swf,"
             f"http://cdn{n}.example.com/b.swf"], "mxmlc", {})


@reg("mx-style")
def b_mx_style(rng):
    bg = "#%06X" % rng.randrange(0x1000000)
    n = rng.randrange(1000)
    main = (f"""<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Style>
    .myClass{n} {{ backgroundColor: {bg}; color: #00FF00; }}
  </fx:Style>
  <s:Label text="styled{n}" styleName="myClass{n}"/>
</s:Application>
""")
    return ({"App.mxml": main}, "App.mxml", [], "mxmlc", {})


@reg("externs-src")
def b_externs_src(rng):
    helper = ("package com.e {\n public class Helper {\n"
              f"  public var v:int = {rng.randrange(99)};\n"
              "  public function Helper() {}\n }\n}\n")
    main = ("package {\n import com.e.Helper;\n public class UseE {\n"
            "  public function UseE() {\n"
            "   var h:Helper = new Helper();\n   trace(h.v);\n  }\n }\n}\n")
    return ({"UseE.as": main, "src/com/e/Helper.as": helper},
            "UseE.as",
            ["-compiler.source-path+=src",
             "-externs=com.e.Helper"], "mxmlc", {})


@reg("mx-locale")
def b_mx_locale(rng):
    loc = ["en_US", "ja_JP"][rng.randrange(2)]
    return ({"App.mxml": V3.app_mxml(rng)}, "App.mxml",
            [f"-locale={loc}"], "mxmlc", {})


@reg("mx-preloader2")
def b_mx_preloader2(rng):
    files = {"App.mxml": V3.app_mxml(
        rng, extra_attrs=' preloader="com.rsl.MyFactory"'),
        "src/com/rsl/MyFactory.as": (
            "package com.rsl { public class MyFactory { "
            "public function MyFactory() {} } }\n")}
    return (files, "App.mxml",
            ["-compiler.source-path+=src",
             "-compiler.preloader+=com.rsl.MyFactory"], "mxmlc", {})


@reg("mx-dpi")
def b_mx_dpi(rng):
    n = rng.randrange(100)
    main = V3.app_mxml(
        rng, extra_attrs=f' runtimeDPIProvider="com.rsl.MyDPI{n}"')
    files = {"App.mxml": main,
             "src/com/rsl/MyDPI.as": (
                 "package com.rsl {\n public class MyDPI {\n"
                 "  public function MyDPI() {}\n"
                 "  public function get runtimeDPI():Number "
                 "{ return 160; }\n }\n}\n")}
    files[f"src/com/rsl/MyDPI{n}.as"] = (
        "package com.rsl {\n public class MyDPI%d {\n"
        "  public function MyDPI%d() {}\n }\n}\n" % (n, n))
    return (files, "App.mxml",
            ["-compiler.source-path+=src", "-compiler.mobile=true"],
            "mxmlc", {})


@reg("mx-frames2")
def b_mx_frames2(rng):
    return ({"App.mxml": V3.app_mxml(rng), "libs/libA.swc": "SWC:libA"},
            "App.mxml",
            ["-compiler.library-path+=libs/libA.swc",
             "-frames.frame+=fr1,App",
             "-frames.frame+=fr2,com.acme.Foo"], "mxmlc", {})


@reg("mx-all")
def b_mx_all(rng):
    n = rng.randrange(100)
    bg = "#%06X" % rng.randrange(0x1000000)
    script = ("""[Embed(source="font.ttf", fontName="MxFont",
         mimeType="application/x-font-truetype",
         unicodeRange="U+0020-007E")]
    public static var MxFontCls:Class;""")
    body = f'<s:Label text="all{n}" fontFamily="MxFont"/>'
    main = (f"""<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark"
               backgroundColor="{bg}"
               runtimeDPIProvider="com.rsl.MyDPI">
  <fx:Style>
    .all{n} {{ backgroundColor: {bg}; }}
  </fx:Style>
  <fx:Script><![CDATA[
    {script}
  ]]></fx:Script>
  {body}
</s:Application>
""")
    dpi = ("package com.rsl {\n public class MyDPI {\n"
           "  public function MyDPI() {}\n }\n}\n")
    return ({"App.mxml": main, "font.ttf": "ASSET:font.ttf",
             "src/com/rsl/MyDPI.as": dpi,
             "locale/en_US/MyBundle.properties": "greeting=Hi\n",
             "libs/libRsl.swc": "SWC:libRsl"},
            "App.mxml",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             "-runtime-shared-library-path+=libs/libRsl.swc,"
             f"http://cdn{n}.example.com/a.swf,"
             f"http://cdn{n}.example.com/a-policy.xml",
             "-remove-unused-rsls",
             "-runtime-shared-libraries="
             f"http://cdn{n}.example.com/b.swf",
             "-locale=en_US", "-source-path+=locale/{locale}",
             "-include-resource-bundles=MyBundle",
             "-frames.frame+=fr1,App",
             "-keep-generated-actionscript",
             "-compiler.mobile=true",
             "-debug=true"],
            "mxmlc", {})


@reg("lib-twice")
def b_lib_twice(rng):
    return ({"Main.as": V.MAIN_AS, "libs/libA.swc": "SWC:libA"},
            "Main.as",
            ["-compiler.library-path+=libs/libA.swc",
             "-compiler.library-path+=libs/libA.swc"], "mxmlc", {})


@reg("c-rsl")
def b_c_rsl(rng):
    v = rng.randrange(100)
    return ({"com/rsl/Widget.as": "LIBSRC:libRsl/com/rsl/Widget.as",
             "com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as",
             "libs/libRsl.swc": "SWC:libRsl"},
            "", ["-source-path=.", "-include-classes=com.rsl.Widget,com.acme.Foo",
                 "-runtime-shared-library-path+=libs/libRsl.swc,"
                 "http://example.com/r/libRsl.swf",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})
