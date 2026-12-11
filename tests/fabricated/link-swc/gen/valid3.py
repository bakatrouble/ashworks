"""Round-3 valid link-swc builders: MXML applications, debug/optimize, misc."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid as V  # noqa: E402

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


def app_mxml(rng, extra_attrs="", body=None, script=""):
    n = rng.randrange(1000)
    label = body or f'<s:Label text="hi{n}"/>'
    return (f"""<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark"{extra_attrs}>
  <fx:Script><![CDATA[
    {script}
  ]]></fx:Script>
  {label}
</s:Application>
""")


@reg("mx-plain")
def b_mx_plain(rng):
    return ({"App.mxml": app_mxml(rng)}, "App.mxml", [], "mxmlc", {})


@reg("mx-attrs")
def b_mx_attrs(rng):
    bg = "#%06X" % rng.randrange(0x1000000)
    fr = 12 + rng.randrange(48)
    w = 400 + rng.randrange(600)
    h = 300 + rng.randrange(400)
    attrs = (f' backgroundColor="{bg}" frameRate="{fr}"'
             f' width="{w}" height="{h}"')
    return ({"App.mxml": app_mxml(rng, extra_attrs=attrs)}, "App.mxml",
            [], "mxmlc", {})


@reg("mx-preloader")
def b_mx_preloader(rng):
    files = {"App.mxml": app_mxml(rng, extra_attrs=' preloader="com.rsl.MyFactory"'),
             "src/com/rsl/MyFactory.as": (
                 "package com.rsl { public class MyFactory { "
                 "public function MyFactory() {} } }\n")}
    return (files, "App.mxml", ["-compiler.source-path+=src"], "mxmlc", {})


@reg("mx-rsl")
def b_mx_rsl(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return ({"App.mxml": app_mxml(rng), "libs/libRsl.swc": "SWC:libRsl"},
            "App.mxml",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}"],
            "mxmlc", {})


@reg("mx-rsl-cd")
def b_mx_rsl_cd(rng):
    n = rng.randrange(100)
    return ({"App.mxml": app_mxml(rng), "libs/libRsl.swc": "SWC:libRsl"},
            "App.mxml",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             "-runtime-shared-library-path+=libs/libRsl.swc,"
             f"http://cdn{n}.example.com/a.swf,"
             f"http://cdn{n}.example.com/a-policy.xml"],
            "mxmlc", {})


@reg("mx-rsl-cd-unused")
def b_mx_rsl_cd_unused(rng):
    files, main, argv, tool, opts = b_mx_rsl_cd(rng)
    return (files, main, argv + ["-remove-unused-rsls"], tool, opts)


@reg("mx-frames")
def b_mx_frames(rng):
    return ({"App.mxml": app_mxml(rng)}, "App.mxml",
            ["-frames.frame+=fr1,App",
             "-frames.frame+=fr2,App"], "mxmlc", {})


@reg("mx-keepgen")
def b_mx_keepgen(rng):
    files, main, argv, tool, opts = b_mx_rsl(rng)
    return (files, main, argv + ["-keep-generated-actionscript"], tool, opts)


@reg("mx-font")
def b_mx_font(rng):
    n = rng.randrange(1000)
    script = ("""[Embed(source="font.ttf", fontName="MxFont",
         mimeType="application/x-font-truetype",
         unicodeRange="U+0020-007E")]
    public static var MxFontCls:Class;""")
    body = (f'<s:Label text="hi{n}" fontFamily="MxFont" '
            f'fontSize="{12 + rng.randrange(20)}"/>')
    main = app_mxml(rng, script=script, body=body)
    return ({"App.mxml": main, "font.ttf": "ASSET:font.ttf"},
            "App.mxml", [], "mxmlc", {})


@reg("mx-font-rsl")
def b_mx_font_rsl(rng):
    files, main, argv, tool, opts = b_mx_font(rng)
    files["libs/libRsl.swc"] = "SWC:libRsl"
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    argv = ["-compiler.external-library-path+=libs/libRsl.swc",
            f"-runtime-shared-library-path+=libs/libRsl.swc,{host}"]
    return (files, main, argv, tool, opts)


@reg("mx-rb")
def b_mx_rb(rng):
    n = rng.randrange(100)
    props = f"greeting=Hello{n}\nfarewell=Bye{n}\n"
    return ({"App.mxml": app_mxml(rng),
             "locale/en_US/MyBundle.properties": props},
            "App.mxml",
            ["-locale=en_US", "-source-path+=locale/{locale}",
             "-include-resource-bundles=MyBundle"], "mxmlc", {})


@reg("mx-theme")
def b_mx_theme(rng):
    return ({"App.mxml": app_mxml(rng)}, "App.mxml",
            ["-compiler.theme+=<FLEX>/frameworks/themes/Halo/halo.swc"],
            "mxmlc", {})


@reg("mx-includes")
def b_mx_includes(rng):
    return ({"App.mxml": app_mxml(rng), "libs/libA.swc": "SWC:libA"},
            "App.mxml",
            ["-compiler.library-path+=libs/libA.swc",
             "-includes=com.acme.Foo"], "mxmlc", {})


@reg("mx-module")
def b_mx_module(rng):
    n = rng.randrange(1000)
    mod = (f"""<?xml version="1.0" encoding="utf-8"?>
<mx:Module xmlns:fx="http://ns.adobe.com/mxml/2009"
           xmlns:mx="library://ns.adobe.com/flex/mx">
  <mx:Label text="mod{n}"/>
</mx:Module>
""")
    return ({"Mod.mxml": mod}, "Mod.mxml", [], "mxmlc", {})


@reg("mx-metadata")
def b_mx_metadata(rng):
    w = ["Kurumi", "MxApp"][rng.randrange(2)]
    return ({"App.mxml": app_mxml(rng)}, "App.mxml",
            [f"-metadata.title={w} {rng.randrange(100)}",
             f"-metadata.creator={w}-creator"], "mxmlc", {})


@reg("mx-swfver")
def b_mx_swfver(rng):
    v = [10, 18][rng.randrange(2)]
    return ({"App.mxml": app_mxml(rng)}, "App.mxml",
            [f"-swf-version={v}"], "mxmlc", {})


@reg("mx-debug")
def b_mx_debug(rng):
    return ({"App.mxml": app_mxml(rng)}, "App.mxml",
            ["-debug=true"], "mxmlc", {})


@reg("mx-noopt")
def b_mx_noopt(rng):
    return ({"App.mxml": app_mxml(rng)}, "App.mxml",
            ["-optimize=false"], "mxmlc", {})


@reg("debug")
def b_debug(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n")},
            "Solo.as", ["-debug=true"], "mxmlc", {})


@reg("noopt")
def b_noopt(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n")},
            "Solo.as", ["-optimize=false"], "mxmlc", {})


@reg("debug-noopt")
def b_debug_noopt(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n")},
            "Solo.as", ["-debug=true", "-optimize=false"], "mxmlc", {})


@reg("externs-unknown")
def b_externs_unknown(rng):
    return ({"Main.as": V.MAIN_AS, "libs/libA.swc": V._swc("libA")},
            "Main.as", ["-compiler.library-path+=libs/libA.swc",
                        "-externs=com.nope.Missing"], "mxmlc", {})
