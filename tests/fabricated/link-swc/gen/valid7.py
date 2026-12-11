"""Round-7 valid/invalid link-swc builders (resource-bundle list, library metadata)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid as V
import valid3 as V3

BUILDERS: dict[str, object] = {}
IBUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


def ireg(name):
    def deco(fn):
        IBUILDERS[name] = fn
        return fn
    return deco


@reg("mx-rb-list")
def b_mx_rb_list(rng):
    n = rng.randrange(100)
    props = f"greeting=Hello{n}\nfarewell=Bye{n}\n"
    return ({"App.mxml": V3.app_mxml(rng),
             "locale/en_US/MyBundle.properties": props},
            "App.mxml",
            ["-locale=en_US", "-source-path+=locale/{locale}",
             "-include-resource-bundles=MyBundle",
             "-resource-bundle-list=rb.txt"], "mxmlc", {})


@reg("mx-keepmeta-lib")
def b_mx_keepmeta_lib(rng):
    return ({"App.mxml": V3.app_mxml(rng), "libs/libA.swc": "SWC:libA"},
            "App.mxml",
            ["-compiler.library-path+=libs/libA.swc",
             "-includes=com.acme.Foo",
             "-compiler.keep-as3-metadata+=Bindable"], "mxmlc", {})


@reg("rsl-factory-theme")
def b_rsl_factory_theme(rng):
    host = f"http://example{rng.randrange(3)}.com/r/libRsl.swf"
    files = {"UseWidgetF.as": (
        "package {\n import com.rsl.Widget;\n import com.rsl.MyFactory;\n"
        " [Frame(factoryClass=\"com.rsl.MyFactory\")]\n"
        " public class UseWidgetF {\n  public function UseWidgetF() {\n"
        "   var w:Widget = new Widget();\n"
        "   trace(w.area());\n  }\n }\n}\n"),
        "src/com/rsl/MyFactory.as": (
            "package com.rsl {\n public class MyFactory {\n"
            "  public function MyFactory() {}\n }\n}\n"),
        "libs/libA.swc": "SWC:libA",
        "libs/libRsl.swc": "SWC:libRsl"}
    return (files, "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.library-path+=libs/libA.swc",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-compiler.theme+=<FLEX>/frameworks/themes/Halo/halo.swc"],
            "mxmlc", {})


@ireg("mx-rb-list-badpath")
def b_mx_rb_list_badpath(rng):
    files, main, argv, tool, opts = b_mx_rb_list(rng)
    argv = [a for a in argv if not a.startswith("-resource-bundle-list")]
    argv.append("-resource-bundle-list=/nonexistent/dir/rb.txt")
    return (files, main, argv, tool, opts)
