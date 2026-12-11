"""Round-5 invalid link-swc builders (catalog surgery, icon/rb diagnostics)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid3 as V3

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


@reg("extraelem")
def b_extraelem(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n"),
             "libs/bad.swc": "BAD:extraelem"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("asicrc")
def b_asicrc(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n"),
             "libs/bad.swc": "BAD:asicrc"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("mx-style-bad")
def b_mx_style_bad(rng):
    main = ("""<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark"
               styleName="myRoot">
  <fx:Style>
    .myRoot { backgroundColor: notacolor; }
  </fx:Style>
  <s:Label text="styled"/>
</s:Application>
""")
    return ({"App.mxml": main}, "App.mxml", [], "mxmlc", {})


@reg("c-rb-missing")
def b_c_rb_missing(rng):
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-include-resource-bundles=NopeBundle",
                 "-output=out.swc"], "compc", {"out": "out.swc"})


@reg("c-icon-missing")
def b_c_icon_missing(rng):
    return ({"com/ico/Iconed2.as": (
                "package com.ico {\n [IconFile(\"nope.png\")]\n"
                " public class Iconed2 {\n  public function Iconed2() {}\n }\n}\n")},
            "", ["-source-path=.", "-include-classes=com.ico.Iconed2",
                 "-output=out.swc"], "compc", {"out": "out.swc"})
