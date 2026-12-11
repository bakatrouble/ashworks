"""Round-8 valid link-swc builders (compat deps, namespace sources)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


@reg("as-compat-dep")
def b_as_compat_dep(rng):
    main = ("package {\n import com.acme.Foo;\n public class Main {\n"
            "  public function Main() {\n"
            "   var f:Foo = new Foo();\n   trace(f.hello(\"m\"));\n  }\n }\n}\n")
    return ({"Main.as": main, "libs/libHiMin.swc": "SWC:libHiMin"},
            "Main.as",
            ["-compiler.mxml.compatibility-version=3.0.0",
             "-compiler.library-path+=libs/libHiMin.swc",
             "-includes=com.acme.Foo"], "mxmlc", {})


@reg("c-ns-missing-src")
def b_c_ns_missing_src(rng):
    return ({"ns-manifest.xml": (
                "<componentPackage>\n"
                ' <component id="Missing" class="com.nope.Missing"/>\n'
                "</componentPackage>\n")},
            "", ["-source-path=.",
                 "-compiler.namespaces.namespace"
                 "+=http://x.example.com/ns,ns-manifest.xml",
                 "-include-namespaces+=http://x.example.com/ns",
                 "-output=out.swc"], "compc", {"out": "out.swc"})
