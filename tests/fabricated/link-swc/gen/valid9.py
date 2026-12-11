"""Round-9 valid link-swc builders (namespace maps, benchmark, compc libs)."""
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


@reg("ns-map")
def b_ns_map(rng):
    return ({"UseNs.as": V.USE_NS_AS, "libs/libNs.swc": "SWC:libNs",
             "ns-manifest.xml": "LIBSRC:libNs/ns-manifest.xml"},
            "UseNs.as",
            ["-compiler.library-path+=libs/libNs.swc",
             "-compiler.namespaces.namespace"
             "+=http://acme.example.com/ns,ns-manifest.xml"],
            "mxmlc", {})


@reg("benchmark")
def b_benchmark(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n")},
            "Solo.as", ["-benchmark=true"], "mxmlc", {})


@reg("c-includelibs")
def b_c_includelibs(rng):
    v = rng.randrange(100)
    return ({"libs/libA.swc": "SWC:libA"},
            "", ["-source-path=.",
                 "-compiler.include-libraries+=libs/libA.swc",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})
