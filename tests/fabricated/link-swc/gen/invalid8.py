"""Round-8 invalid link-swc builders (zip/catalog surgery, manifests)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

SOLO = ("package { public class Solo { "
        "public function Solo() { trace(\"solo\"); } } }\n")

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


def _bad(kind):
    def fn(rng):
        return ({"Solo.as": SOLO, "libs/bad.swc": f"BAD:{kind}"},
                "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
                "mxmlc", {})
    fn.__name__ = f"b_{kind}"
    return fn


for _kind in ("stored", "emptyzip", "emptycatalog", "emptydef",
              "feature", "nofile"):
    BUILDERS[_kind] = _bad(_kind)


@reg("ns-dupcomp")
def b_ns_dupcomp(rng):
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as",
             "ns-manifest.xml": (
                 "<componentPackage>\n"
                 ' <component id="Foo" class="com.acme.Foo"/>\n'
                 ' <component id="Foo" class="com.acme.Foo"/>\n'
                 "</componentPackage>\n")},
            "", ["-source-path=.",
                 "-compiler.namespaces.namespace"
                 "+=http://acme.example.com/ns,ns-manifest.xml",
                 "-include-namespaces+=http://acme.example.com/ns",
                 "-output=out.swc"], "compc", {"out": "out.swc"})


@reg("ns-empty-uri")
def b_ns_empty_uri(rng):
    return ({"com/acme/NsApi.as": "LIBSRC:libNs/com/acme/NsApi.as",
             "ns-manifest.xml": "LIBSRC:libNs/ns-manifest.xml"},
            "", ["-source-path=.",
                 "-compiler.namespaces.namespace+=,ns-manifest.xml",
                 "-include-namespaces+=",
                 "-output=out.swc"], "compc", {"out": "out.swc"})
