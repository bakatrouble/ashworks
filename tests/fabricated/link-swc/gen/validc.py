"""compc-case builders for link-swc (SWC-writing side)."""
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

# --- compc cases (tool=compc): exercise the SWC-writing side ---


@reg("c-classes")
def b_c_classes(rng):
    v = rng.randrange(100)
    return ({"com/acme/Foo.as": V._asset_src("libA/com/acme/Foo.as"),
             "com/acme/Bar.as": V._asset_src("libA/com/acme/Bar.as")},
            "", ["-source-path=.", "-include-classes=com.acme.Foo,com.acme.Bar",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("c-sources")
def b_c_sources(rng):
    v = rng.randrange(100)
    return ({"com/dir/Helper.as": "LIBSRC:libDir/com/dir/Helper.as"},
            "", ["-source-path=.", "-include-sources=com",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("c-namespaces")
def b_c_namespaces(rng):
    v = rng.randrange(100)
    return ({"com/acme/NsApi.as": V._asset_src("libNs/com/acme/NsApi.as"),
             "ns-manifest.xml": V._asset_src("libNs/ns-manifest.xml")},
            "", ["-source-path=.",
                 "-compiler.namespaces.namespace"
                 "+=http://acme.example.com/ns,ns-manifest.xml",
                 "-include-namespaces+=http://acme.example.com/ns",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("c-file")
def b_c_file(rng):
    v = rng.randrange(100)
    return ({"com/acme/Foo.as": V._asset_src("libA/com/acme/Foo.as"),
             "data/greeting.txt": "hello compc fixture\n"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-include-file=GREETING,data/greeting.txt",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("c-stylesheet")
def b_c_stylesheet(rng):
    v = rng.randrange(100)
    return ({"com/acme/Foo.as": V._asset_src("libA/com/acme/Foo.as"),
             "extra.css": V._asset_src("libFile/extra.css")},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-include-stylesheet=EXTRA,extra.css",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})


@reg("c-directory")
def b_c_directory(rng):
    v = rng.randrange(100)
    return ({"com/dir/Helper.as": "LIBSRC:libDir/com/dir/Helper.as"},
            "", ["-source-path=.", "-directory=true",
                 "-include-sources=com", f"-output=out{v}"],
            "compc", {"out": f"out{v}", "isdir": True})


@reg("c-nodigest")
def b_c_nodigest(rng):
    v = rng.randrange(100)
    return ({"com/rsl/Widget.as": V._asset_src("libRsl/com/rsl/Widget.as")},
            "", ["-source-path=.", "-include-classes=com.rsl.Widget",
                 "-compute-digest=false", f"-output=out{v}.swc"],
            "compc", {"out": f"out{v}.swc"})
