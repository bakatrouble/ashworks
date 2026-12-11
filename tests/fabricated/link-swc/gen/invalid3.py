"""Round-3 invalid link-swc builders (MXML errors, link-report write failure)."""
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


@reg("mx-badns")
def b_mx_badns(rng):
    main = ("""<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark"
               xmlns:q="http://ns.adobe.com/flex/nope">
  <q:Widget text="hi"/>
</s:Application>
""")
    return ({"App.mxml": main}, "App.mxml", [], "mxmlc", {})


@reg("mx-rsl-missing")
def b_mx_rsl_missing(rng):
    files, main, argv, tool, opts = V3.b_mx_rsl(rng)
    argv = ["-runtime-shared-library-path+=libs/nope.swc,"
            "http://example.com/r/nope.swf"]
    return (files, main, argv, tool, opts)


@reg("linkreport-isdir")
def b_linkreport_isdir(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n"),
             "lrdir/.keep": ""},
            "Solo.as", ["-link-report=lrdir"], "mxmlc", {})
