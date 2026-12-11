"""Round-2 valid link-swc builders: RSL codegen, metadata, fonts, archives."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid as V

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


WIDGET_F_AS = """package {
  import com.rsl.Widget;
  import com.rsl.MyFactory;
  [Frame(factoryClass="com.rsl.MyFactory")]
  public class UseWidgetF {
    public function UseWidgetF() {
      var w:Widget = new Widget();
      var f:MyFactory = new MyFactory();
      trace(w.area());
    }
  }
}
"""

FACTORY_AS = """package com.rsl {
  public class MyFactory {
    public var tag:String = "f";
    public function MyFactory() {}
  }
}
"""

FONT_APP_AS = """package {
  import flash.text.Font;
  public class FontApp {
    [Embed(source="font.ttf", fontName="MyFont",
           mimeType="application/x-font-truetype",
           unicodeRange="U+0020-007E")]
    public static var MyFontCls:Class;
    public function FontApp() {
      Font.registerFont(MyFontCls);
      trace("font");
    }
  }
}
"""

FONT_RSL_AS = """package {
  import com.rsl.Widget;
  import com.rsl.MyFactory;
  import flash.text.Font;
  [Frame(factoryClass="com.rsl.MyFactory")]
  public class FontRslApp {
    [Embed(source="font.ttf", fontName="MyFont",
           mimeType="application/x-font-truetype",
           unicodeRange="U+0020-007E")]
    public static var MyFontCls:Class;
    public function FontRslApp() {
      Font.registerFont(MyFontCls);
      var w:Widget = new Widget();
      trace(w.area());
    }
  }
}
"""

SWF_META = '[SWF(width="{w}", height="{h}", backgroundColor="{bg}", frameRate="{fr}")]'


def _factory_files(extra_main, extra_src=None):
    files = {extra_main[0]: extra_main[1],
             "src/com/rsl/MyFactory.as": FACTORY_AS,
             "libs/libRsl.swc": "SWC:libRsl"}
    if extra_src:
        files.update(extra_src)
    return files


@reg("rsl-factory")
def b_rsl_factory(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}"],
            "mxmlc", {})


@reg("rsl-factory-static")
def b_rsl_factory_static(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-static-link-runtime-shared-libraries"], "mxmlc", {})


@reg("rsl-factory-unused")
def b_rsl_factory_unused(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-remove-unused-rsls"], "mxmlc", {})


@reg("rsl-factory-force")
def b_rsl_factory_force(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-runtime-shared-library-settings.force-rsls+=libs/libRsl.swc"],
            "mxmlc", {})


@reg("rsl-factory-preloader")
def b_rsl_factory_preloader(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-compiler.preloader+=com.rsl.MyFactory"], "mxmlc", {})


@reg("rsl-factory-keepgen")
def b_rsl_factory_keepgen(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-keep-generated-actionscript"], "mxmlc", {})


@reg("frames-rsl")
def b_frames_rsl(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    files = _factory_files(("UseWidgetF.as", WIDGET_F_AS))
    files["libs/libA.swc"] = "SWC:libA"
    return (files, "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             "-compiler.library-path+=libs/libA.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-frames.frame+=fr1,UseWidgetF",
             "-frames.frame+=fr2,com.acme.Foo"], "mxmlc", {})


@reg("swfmeta")
def b_swfmeta(rng):
    w = 400 + rng.randrange(600)
    h = 300 + rng.randrange(400)
    bg = "#%06X" % rng.randrange(0x1000000)
    fr = 12 + rng.randrange(48)
    main = ("package { %s public class SwfMetaApp { "
            "public function SwfMetaApp() { trace(\"m\"); } } }\n"
            % SWF_META.format(w=w, h=h, bg=bg, fr=fr))
    return ({"SwfMetaApp.as": main}, "SwfMetaApp.as", [], "mxmlc", {})


@reg("font-embed")
def b_font_embed(rng):
    return ({"FontApp.as": FONT_APP_AS, "font.ttf": "ASSET:font.ttf"},
            "FontApp.as", [], "mxmlc", {})


@reg("font-rsl")
def b_font_rsl(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    files = _factory_files(("FontRslApp.as", FONT_RSL_AS))
    files["font.ttf"] = "ASSET:font.ttf"
    return (files, "FontRslApp.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}"],
            "mxmlc", {})


@reg("signed")
def b_signed(rng):
    return ({"UseWidget.as": V.USE_WIDGET_AS, "libs/lib.swc": "BAD:signed"},
            "UseWidget.as",
            ["-compiler.library-path+=libs/lib.swc",
             "-verify-digests"], "mxmlc", {})


@reg("asi")
def b_asi(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/lib.swc": "BAD:asi"},
            "Solo.as", ["-compiler.library-path+=libs/lib.swc"],
            "mxmlc", {})


@reg("multidef")
def b_multidef(rng):
    return ({"Main.as": V.MAIN_AS, "libs/lib.swc": "BAD:multidef"},
            "Main.as", ["-compiler.library-path+=libs/lib.swc"],
            "mxmlc", {})


@reg("mobile")
def b_mobile(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.mobile=true"], "mxmlc", {})


@reg("preloader-ok")
def b_preloader_ok(rng):
    return (_factory_files(("UseWidgetF.as", WIDGET_F_AS)),
            "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             "-compiler.preloader+=com.rsl.MyFactory"], "mxmlc", {})


@reg("inherit-deps-only")
def b_inherit_deps_only(rng):
    return ({"UseBaz.as": V.USE_BAZ_AS, "libs/libA.swc": "SWC:libA",
             "libs/libB.swc": "SWC:libB"},
            "UseBaz.as",
            ["-compiler.library-path+=libs/libB.swc",
             "-compiler.library-path+=libs/libA.swc",
             "-includes=com.beta.Baz",
             "-include-inheritance-dependencies-only"], "mxmlc", {})


@reg("lib-dir-swc")
def b_lib_dir_swc(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/foo.swc/placeholder.txt": "dir\n"},
            "Solo.as", ["-compiler.library-path+=libs/foo.swc"],
            "mxmlc", {})


@reg("locale-token")
def b_locale_token(rng):
    loc = ["en_US", "ja_JP"][rng.randrange(2)]
    return ({"Solo.as": V.SOLO_AS, "libs/libA.swc": "SWC:libA"},
            "Solo.as", [f"-locale={loc}",
                        "-compiler.library-path+=libs/{locale}"],
            "mxmlc", {})


# --- compc round 2 ---

@reg("c-sizereport")
def b_c_sizereport(rng):
    v = rng.randrange(100)
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as",
             "com/acme/Bar.as": "LIBSRC:libA/com/acme/Bar.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo,com.acme.Bar",
                 f"-output=out{v}.swc", f"-size-report=size{v}.txt"],
            "compc", {"out": f"out{v}.swc"})


@reg("c-linkreport")
def b_c_linkreport(rng):
    v = rng.randrange(100)
    return ({"com/beta/Baz.as": "LIBSRC:libB/com/beta/Baz.as",
             "libs/libA.swc": "SWC:libA"},
            "", ["-source-path=.",
                 "-compiler.external-library-path+=libs/libA.swc",
                 "-include-classes=com.beta.Baz",
                 f"-output=out{v}.swc", f"-link-report=link{v}.xml"],
            "compc", {"out": f"out{v}.swc"})


@reg("theme")
def b_theme(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.theme+=<FLEX>/frameworks/themes/Halo/halo.swc"],
            "mxmlc", {})


@reg("multiroot")
def b_multiroot(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/libA.swc": V._swc("libA")},
            "Solo.as",
            ["-compiler.library-path+=libs/libA.swc",
             "-includes=com.acme.Foo", "-includes=com.acme.Bar"],
            "mxmlc", {})


@reg("noreports")
def b_noreports(rng):
    return ({"Main.as": V.MAIN_AS, "libs/libA.swc": V._swc("libA")},
            "Main.as", ["-compiler.library-path+=libs/libA.swc"],
            "mxmlc", {"noreport": True})


@reg("ns")
def b_ns(rng):
    return ({"UseNs.as": V.USE_NS_AS, "libs/libNs.swc": V._swc("libNs")},
            "UseNs.as", ["-compiler.library-path+=libs/libNs.swc"],
            "mxmlc", {})


@reg("inclfile")
def b_inclfile(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/libFile.swc": V._swc("libFile")},
            "Solo.as", ["-compiler.include-libraries+=libs/libFile.swc"],
            "mxmlc", {})


@reg("direxp")
def b_direxp(rng):
    return ({"UseHelper.as": V.USE_HELPER_AS,
             "exploded/catalog.xml": "ASSET:libDir/catalog.xml",
             "exploded/library.swf": "ASSET:libDir/library.swf"},
            "UseHelper.as", ["-compiler.library-path+=exploded"],
            "mxmlc", {})


@reg("mix")
def b_mix(rng):
    return ({"UseMix.as": V.USE_MIX_AS, "libs/libB.swc": V._swc("libB"),
             "src/com/acme/Foo.as": V._asset_src("libA/com/acme/Foo.as"),
             "src/com/acme/Bar.as": V._asset_src("libA/com/acme/Bar.as")},
            "UseMix.as",
            ["-compiler.source-path+=src",
             "-compiler.library-path+=libs/libB.swc",
             "-compiler.external-library-path+=libs/libB.swc"],
            "mxmlc", {})



