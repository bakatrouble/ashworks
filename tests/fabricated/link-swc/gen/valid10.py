"""Round-10 link-swc builders (link-report write failure, factory frames)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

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


@reg("rsl-factory-frames")
def b_rsl_factory_frames(rng):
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
        "libs/libRsl.swc": "SWC:libRsl"}
    return (files, "UseWidgetF.as",
            ["-compiler.source-path+=src",
             "-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-frames.frame+=fr1,UseWidgetF",
             "-frames.frame+=fr2,com.rsl.MyFactory"],
            "mxmlc", {})


@ireg("linkreport-badpath")
def b_linkreport_badpath(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n")},
            "Solo.as", ["-link-report=/nonexistent/dir/x.xml"],
            "mxmlc", {})


@ireg("c-linkreport-badpath")
def b_c_linkreport_badpath(rng):
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-output=out.swc",
                 "-link-report=/nonexistent/dir/x.xml"],
            "compc", {"out": "out.swc"})
