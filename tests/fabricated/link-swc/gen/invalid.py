"""Invalid link-swc case builders: each aims at one diagnostic or error branch."""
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


@reg("missing-lib")
def b_missing_lib(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.library-path+=nope.swc"], "mxmlc", {})


@reg("lib-plainfile")
def b_lib_plainfile(rng):
    return ({"Solo.as": V.SOLO_AS, "note.txt": "just text\n"},
            "Solo.as", ["-compiler.library-path+=note.txt"], "mxmlc", {})


@reg("lib-emptydir")
def b_lib_emptydir(rng):
    return ({"Solo.as": V.SOLO_AS, "empty/.keep": ""},
            "Solo.as", ["-compiler.library-path+=empty"], "mxmlc", {})


@reg("corrupt")
def b_corrupt(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/bad.swc": "BAD:corrupt"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("trunc")
def b_trunc(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/bad.swc": "BAD:trunc"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("nocatalog")
def b_nocatalog(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/bad.swc": "BAD:nocatalog"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("badxml")
def b_badxml(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/bad.swc": "BAD:badxml"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("dupdef")
def b_dupdef(rng):
    return ({"UseDup.as": V.USE_DUP_AS, "libs/bad.swc": "BAD:dupdef"},
            "UseDup.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("badversion")
def b_badversion(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/bad.swc": "BAD:badversion"},
            "Solo.as", ["-compiler.library-path+=libs/bad.swc"],
            "mxmlc", {})


@reg("sourcepath-missing")
def b_sourcepath_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.source-path+=nopdir"], "mxmlc", {})


@reg("loadext-missing")
def b_loadext_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-load-externs=nope.xml"], "mxmlc", {})


@reg("loadext-bad")
def b_loadext_bad(rng):
    n = rng.randrange(3)
    bodies = ["<externs><unclosed>",
              "not xml at all {{{",
              "<externs><symbol></externs>"]
    return ({"Solo.as": V.SOLO_AS, "ext.xml": bodies[n]},
            "Solo.as", ["-load-externs=ext.xml"], "mxmlc", {})


@reg("includelibs-missing")
def b_includelibs_missing(rng):
    return ({"Solo.as": V.SOLO_AS},
            "Solo.as", ["-compiler.include-libraries+=nope.swc"],
            "mxmlc", {})


@reg("includes-unknown")
def b_includes_unknown(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/libA.swc": "SWC:libA"},
            "Solo.as", ["-compiler.library-path+=libs/libA.swc",
                        "-includes=com.nope.Missing"], "mxmlc", {})


@reg("rsl-missing")
def b_rsl_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-runtime-shared-library-path+=nope.swc,"
             "http://example.com/r/nope.swf"], "mxmlc", {})


@reg("rsl-onecount")
def b_rsl_onecount(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/libRsl.swc": "SWC:libRsl"},
            "Solo.as",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             "-runtime-shared-library-path+=libs/libRsl.swc"], "mxmlc", {})


@reg("frames-unknown")
def b_frames_unknown(rng):
    cls = "com.nope.Missing" if rng.randrange(2) else "com.acme.Missing"
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-frames.frame+=fr1,Solo", f"-frames.frame+=fr2,{cls}"],
            "mxmlc", {})


@reg("theme-missing")
def b_theme_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.theme+=nope.swc"], "mxmlc", {})


@reg("theme-css-missing")
def b_theme_css_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.theme+=nope.css"], "mxmlc", {})


@reg("defsize-bad")
def b_defsize_bad(rng):
    bodies = ["-default-size=abc,def", "-default-size=800",
              "-default-size=-10,-20"]
    return ({"Solo.as": V.SOLO_AS}, "Solo.as", [bodies[rng.randrange(3)]],
            "mxmlc", {})


@reg("sizereport-badpath")
def b_sizereport_badpath(rng):
    return ({"Solo.as": V.SOLO_AS},
            "Solo.as", ["-size-report=/nonexistent/dir/r.txt",
                        "-link-report=lr.xml"], "mxmlc", {})


@reg("usenetwork-bad")
def b_usenetwork_bad(rng):
    v = ["maybe", "2", ""][rng.randrange(3)]
    return ({"Solo.as": V.SOLO_AS}, "Solo.as", [f"-use-network={v}"],
            "mxmlc", {})


@reg("twomains")
def b_twomains(rng):
    return ({"Solo.as": V.SOLO_AS, "Main.as": V.MAIN_AS,
             "libs/libA.swc": "SWC:libA"},
            "Solo.as", ["-compiler.library-path+=libs/libA.swc",
                        "Main.as"], "mxmlc", {})


@reg("rawmeta-empty")
def b_rawmeta_empty(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as", ["-raw-metadata="],
            "mxmlc", {})


@reg("metadate-bad")
def b_metadate_bad(rng):
    v = ["not-a-date", "99999", "12/99/9999"][rng.randrange(3)]
    return ({"Solo.as": V.SOLO_AS}, "Solo.as", [f"-metadata.date={v}"],
            "mxmlc", {})


@reg("externs-load-missing-sym")
def b_externs_load_missing_sym(rng):
    return ({"Solo.as": V.SOLO_AS,
             "ext.xml": "<externs>\n  <symbol>com.nope.Missing</symbol>\n</externs>\n"},
            "Solo.as", ["-load-externs=ext.xml"], "mxmlc", {})


@reg("include-twice-conflict")
def b_include_twice_conflict(rng):
    return ({"Solo.as": V.SOLO_AS, "libs/libA.swc": "SWC:libA",
             "libs/libB.swc": "SWC:libB"},
            "Solo.as",
            ["-compiler.library-path+=libs/libA.swc",
             "-compiler.external-library-path+=libs/libA.swc"],
            "mxmlc", {})


# --- compc invalid cases ---

@reg("c-missing-class")
def b_c_missing_class(rng):
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.nope.Missing",
                 "-output=out.swc"], "compc", {"out": "out.swc"})


@reg("c-missing-source")
def b_c_missing_source(rng):
    return ({"Solo.as": V.SOLO_AS},
            "", ["-source-path=.", "-include-sources=nopdir",
                 "-output=out.swc"], "compc", {"out": "out.swc"})


@reg("c-bad-manifest")
def b_c_bad_manifest(rng):
    n = rng.randrange(2)
    bodies = ["<componentPackage><oops",
              "<componentPackage><component id='x'/></componentPackage>"]
    return ({"com/acme/NsApi.as": "LIBSRC:libNs/com/acme/NsApi.as",
             "ns-manifest.xml": bodies[n]},
            "", ["-source-path=.",
                 "-compiler.namespaces.namespace"
                 "+=http://acme.example.com/ns,ns-manifest.xml",
                 "-include-namespaces+=http://acme.example.com/ns",
                 "-output=out.swc"], "compc", {"out": "out.swc"})


@reg("c-missing-incfile")
def b_c_missing_incfile(rng):
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-include-file=GREETING,data/nope.txt",
                 "-output=out.swc"], "compc", {"out": "out.swc"})


@reg("c-bad-output")
def b_c_bad_output(rng):
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-output=/nonexistent/dir/out.swc"],
            "compc", {"out": "/nonexistent/dir/out.swc"})
