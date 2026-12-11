"""Round-9 invalid link-swc builders (namespace manifest errors, mxmlc side)."""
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


@reg("ns-dupcomp-map")
def b_ns_dupcomp_map(rng):
    return ({"Solo.as": ("package { public class Solo { "
                         "public function Solo() { trace(\"solo\"); } } }\n"),
             "libs/libNs.swc": "SWC:libNs",
             "ns-manifest.xml": (
                 "<componentPackage>\n"
                 ' <component id="NsApi" class="com.acme.NsApi"/>\n'
                 ' <component id="NsApi" class="com.acme.NsApi"/>\n'
                 "</componentPackage>\n")},
            "Solo.as",
            ["-compiler.library-path+=libs/libNs.swc",
             "-compiler.namespaces.namespace"
             "+=http://acme.example.com/ns,ns-manifest.xml"],
            "mxmlc", {})


@reg("ns-empty-manifest")
def b_ns_empty_manifest(rng):
    return ({"com/acme/NsApi.as": "LIBSRC:libNs/com/acme/NsApi.as",
             "ns-manifest.xml": "<componentPackage/>\n"},
            "", ["-source-path=.",
                 "-compiler.namespaces.namespace"
                 "+=http://acme.example.com/ns,ns-manifest.xml",
                 "-include-namespaces+=http://acme.example.com/ns",
                 "-output=out.swc"], "compc", {"out": "out.swc"})
