"""Valid link-swc case builders: each returns (files, main, argv, tool, opts)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

SOLO_AS = """package { public class Solo { public function Solo() { trace("solo"); } } }
"""

MAIN_AS = """package {
  import com.acme.Bar;
  import com.acme.Foo;
  public class Main {
    public function Main() {
      var f:Foo = new Foo();
      var b:Bar = new Bar();
      trace(f.hello("bob") + b.twice("al"));
    }
  }
}
"""

USE_BAZ_AS = """package {
  import com.beta.Baz;
  public class UseBaz {
    public function UseBaz() {
      var z:Baz = new Baz();
      trace(z.greet("zoe"));
    }
  }
}
"""

USE_DUP_AS = """package {
  import com.d.Dup;
  public class UseDup {
    public function UseDup() {
      var d:Dup = new Dup();
      trace(d);
    }
  }
}
"""

USE_CIRC_AS = """package {
  import com.c.One;
  import com.c.Two;
  public class UseCirc {
    public function UseCirc() {
      var a:One = new One();
      var b:Two = new Two();
      trace(a.name() + b.name());
    }
  }
}
"""

USE_WIDGET_AS = """package {
  import com.rsl.Widget;
  public class UseWidget {
    public function UseWidget() {
      var w:Widget = new Widget();
      trace(w.area());
    }
  }
}
"""

USE_NS_AS = """package {
  import com.acme.NsApi;
  public class UseNs {
    public function UseNs() {
      var n:NsApi = new NsApi();
      trace(n.id("x"));
    }
  }
}
"""

USE_HELPER_AS = """package {
  import com.dir.Helper;
  public class UseHelper {
    public function UseHelper() {
      var h:Helper = new Helper();
      trace(h.triple(4));
    }
  }
}
"""

USE_MIX_AS = """package {
  import com.acme.Foo;
  import com.beta.Baz;
  public class UseMix {
    public function UseMix() {
      var f:Foo = new Foo();
      var z:Baz = new Baz();
      trace(f.hello("m") + z.greet("n"));
    }
  }
}
"""

EXT_XML = """<externs>
  <symbol>com.acme.Bar</symbol>
</externs>
"""

META_WORDS = ["Kurumi", "AcmeLib", "LinkTest", "WidgetApp", "Hello"]


def _meta(rng):
    w = META_WORDS[rng.randrange(len(META_WORDS))]
    n = rng.randrange(100)
    return [
        f"-metadata.title={w} {n}",
        f"-metadata.creator={w}-creator",
        f"-metadata.contributor={w}-contrib",
        f"-metadata.language=en",
        f"-metadata.publisher={w}-pub",
        f"-metadata.description=made by {w} case {n}",
    ]


def _size(rng):
    w = 200 + rng.randrange(900)
    h = 200 + rng.randrange(500)
    bg = rng.randrange(0x1000000)
    return [f"-default-size={w},{h}", "-default-frame-rate=24",
            f"-default-background-color=0x{bg:06X}",
            "-default-script-limits=1000,60"]


def _swc(name):
    return f"SWC:{name}"


BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


@reg("plain")
def b_plain(rng):
    return ({"Solo.as": SOLO_AS}, "Solo.as", [], "mxmlc", {})


@reg("lib")
def b_lib(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA")},
            "Main.as", ["-compiler.library-path+=libs/libA.swc"], "mxmlc", {})


@reg("transitive")
def b_transitive(rng):
    return ({"UseBaz.as": USE_BAZ_AS, "libs/libA.swc": _swc("libA"),
             "libs/libB.swc": _swc("libB")},
            "UseBaz.as",
            ["-compiler.library-path+=libs/libB.swc",
             "-compiler.library-path+=libs/libA.swc"], "mxmlc", {})


@reg("libdir")
def b_libdir(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA"),
             "libs/note.txt": "not a swc\n"},
            "Main.as", ["-compiler.library-path+=libs"], "mxmlc", {})


@reg("external")
def b_external(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA")},
            "Main.as", ["-compiler.external-library-path+=libs/libA.swc"],
            "mxmlc", {})


@reg("includelibs")
def b_includelibs(rng):
    return ({"Solo.as": SOLO_AS, "libs/libA.swc": _swc("libA")},
            "Solo.as", ["-compiler.include-libraries+=libs/libA.swc"],
            "mxmlc", {})


@reg("includes")
def b_includes(rng):
    sym = "com.acme.Foo" if rng.randrange(2) else "com.acme.Bar"
    return ({"Solo.as": SOLO_AS, "libs/libA.swc": _swc("libA")},
            "Solo.as", ["-compiler.library-path+=libs/libA.swc",
                        f"-includes={sym}"], "mxmlc", {})


@reg("externs-unused")
def b_externs_unused(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA")},
            "Main.as", ["-compiler.library-path+=libs/libA.swc",
                        "-externs=com.acme.Bar"], "mxmlc", {})


@reg("externs-used")
def b_externs_used(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA")},
            "Main.as", ["-compiler.library-path+=libs/libA.swc",
                        "-externs=com.acme.Foo"], "mxmlc", {})


@reg("loadexterns")
def b_loadexterns(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA"),
             "ext.xml": EXT_XML},
            "Main.as", ["-compiler.library-path+=libs/libA.swc",
                        "-load-externs=ext.xml"], "mxmlc", {})


@reg("sourcepath")
def b_sourcepath(rng):
    return ({"Main.as": MAIN_AS, "src/com/acme/Foo.as": _asset_src("libA/com/acme/Foo.as"),
             "src/com/acme/Bar.as": _asset_src("libA/com/acme/Bar.as")},
            "Main.as", ["-compiler.source-path+=src"], "mxmlc", {})


def _asset_src(path):
    return f"ASSET:{path}"


@reg("overlap-allow")
def b_overlap_allow(rng):
    return ({"Main.as": MAIN_AS, "libs/libA.swc": _swc("libA"),
             "src/com/acme/Foo.as": _asset_src("libA/com/acme/Foo.as")},
            "Main.as",
            ["-compiler.source-path+=src",
             "-compiler.library-path+=libs/libA.swc",
             "-compiler.allow-source-path-overlap=true"], "mxmlc", {})


@reg("dup-across")
def b_dup_across(rng):
    first = "libDup1.swc" if rng.randrange(2) else "libDup2.swc"
    second = "libDup2.swc" if first == "libDup1.swc" else "libDup1.swc"
    return ({"UseDup.as": USE_DUP_AS, f"libs/{first}": _swc(first[:-4]),
             f"libs/{second}": _swc(second[:-4])},
            "UseDup.as",
            [f"-compiler.library-path+=libs/{first}",
             f"-compiler.library-path+=libs/{second}"], "mxmlc", {})


@reg("circular")
def b_circular(rng):
    return ({"UseCirc.as": USE_CIRC_AS, "libs/libCirc1.swc": _swc("libCirc1"),
             "libs/libCirc2.swc": _swc("libCirc2")},
            "UseCirc.as",
            ["-compiler.library-path+=libs/libCirc1.swc",
             "-compiler.library-path+=libs/libCirc2.swc"], "mxmlc", {})


@reg("frames")
def b_frames(rng):
    fr2 = "wgt" if rng.randrange(2) else "second"
    return ({"Solo.as": SOLO_AS, "libs/libA.swc": _swc("libA")},
            "Solo.as",
            ["-compiler.library-path+=libs/libA.swc",
             "-frames.frame+=fr1,Solo",
             f"-frames.frame+={fr2},com.acme.Foo"], "mxmlc", {})


@reg("usenetwork")
def b_usenetwork(rng):
    v = "true" if rng.randrange(2) else "false"
    return ({"Solo.as": SOLO_AS}, "Solo.as", [f"-use-network={v}"],
            "mxmlc", {})


@reg("rsl")
def b_rsl(rng):
    host = f"http://example{rng.randrange(3)}.com/rsl/libRsl.swf"
    return ({"UseWidget.as": USE_WIDGET_AS, "libs/libRsl.swc": _swc("libRsl")},
            "UseWidget.as",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}"],
            "mxmlc", {})


@reg("rsl-static")
def b_rsl_static(rng):
    host = f"http://example{rng.randrange(3)}.com/rsl/libRsl.swf"
    return ({"UseWidget.as": USE_WIDGET_AS, "libs/libRsl.swc": _swc("libRsl")},
            "UseWidget.as",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             f"-runtime-shared-library-path+=libs/libRsl.swc,{host}",
             "-static-link-runtime-shared-libraries"], "mxmlc", {})


@reg("rsl-multi")
def b_rsl_multi(rng):
    n = rng.randrange(100)
    return ({"UseMix.as": USE_MIX_AS, "libs/libA.swc": _swc("libA"),
             "libs/libB.swc": _swc("libB"),
             "libs/libRsl.swc": _swc("libRsl")},
            "UseMix.as",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             "-compiler.library-path+=libs/libB.swc",
             "-compiler.library-path+=libs/libA.swc",
             "-runtime-shared-library-path+=libs/libRsl.swc,"
             f"http://cdn{n}.example.com/a.swf,"
             f"http://cdn{n}.example.com/a-policy.xml,"
             "http://backup.example.com/a.swf,"
             "http://backup.example.com/a-policy.xml"],
            "mxmlc", {})


@reg("rsl-settings")
def b_rsl_settings(rng):
    return ({"UseWidget.as": USE_WIDGET_AS, "libs/libRsl.swc": _swc("libRsl")},
            "UseWidget.as",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             "-runtime-shared-library-path+=libs/libRsl.swc,"
             "http://example.com/r/libRsl.swf",
             "-runtime-shared-library-settings.application-domain"
             "+=libs/libRsl.swc,default,libs/libRsl.swc,default"],
            "mxmlc", {})


@reg("verify")
def b_verify(rng):
    return ({"UseWidget.as": USE_WIDGET_AS, "libs/libRsl.swc": _swc("libRsl")},
            "UseWidget.as",
            ["-compiler.library-path+=libs/libRsl.swc",
             "-verify-digests"], "mxmlc", {})


@reg("nodigest")
def b_nodigest(rng):
    return ({"UseWidget.as": USE_WIDGET_AS,
             "libs/libRslNodigest.swc": _swc("libRslNodigest")},
            "UseWidget.as",
            ["-compiler.library-path+=libs/libRslNodigest.swc"], "mxmlc", {})


@reg("verify-lenient")
def b_verify_lenient(rng):
    lib = "libRslBadDigest" if rng.randrange(2) else "libRslNodigest"
    bad = "BAD:baddigest" if lib == "libRslBadDigest" else _swc("libRslNodigest")
    return ({"UseWidget.as": USE_WIDGET_AS, "libs/lib.swc": bad},
            "UseWidget.as",
            ["-compiler.library-path+=libs/lib.swc",
             "-verify-digests"], "mxmlc", {})


@reg("metadata")
def b_metadata(rng):
    return ({"Solo.as": SOLO_AS}, "Solo.as", _meta(rng), "mxmlc", {})


@reg("rawmeta")
def b_rawmeta(rng):
    n = rng.randrange(1000)
    raw = (f"<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
           f"<rdf:Description><title>Raw {n}</title></rdf:Description></rdf:RDF>")
    return ({"Solo.as": SOLO_AS}, "Solo.as", [f"-raw-metadata={raw}"],
            "mxmlc", {})


@reg("defsize")
def b_defsize(rng):
    return ({"Solo.as": SOLO_AS}, "Solo.as", _size(rng), "mxmlc", {})


