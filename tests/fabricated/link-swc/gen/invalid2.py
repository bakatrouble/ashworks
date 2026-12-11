"""Round-2 invalid link-swc builders (crafted catalogs, loader errors)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid as V
import valid2 as V2

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


WIDGET_G_AS = """package {
  import com.rsl.Widget;
  [Frame(factoryClass="com.nope.Missing")]
  public class UseWidgetG {
    public function UseWidgetG() {
      var w:Widget = new Widget();
      trace(w.area());
    }
  }
}
"""


@reg("circ-pi")
def b_circ_pi(rng):
    return ({"UseCirc.as": V.USE_CIRC_AS, "libs/a.swc": "BAD:circPi1",
             "libs/b.swc": "BAD:circPi2"},
            "UseCirc.as",
            ["-compiler.library-path+=libs/a.swc",
             "-compiler.library-path+=libs/b.swc"], "mxmlc", {})


@reg("part-ext")
def b_part_ext(rng):
    return ({"Main.as": V.MAIN_AS, "libs/lib.swc": "BAD:multidef"},
            "Main.as",
            ["-compiler.library-path+=libs/lib.swc",
             "-externs=com.acme.Foo"], "mxmlc", {})


@reg("factory-missing")
def b_factory_missing(rng):
    return ({"UseWidgetG.as": WIDGET_G_AS, "libs/libRsl.swc": "SWC:libRsl"},
            "UseWidgetG.as",
            ["-compiler.external-library-path+=libs/libRsl.swc",
             "-runtime-shared-library-path+=libs/libRsl.swc,"
             "http://example.com/r/libRsl.swf"], "mxmlc", {})


@reg("preloader-missing")
def b_preloader_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-compiler.preloader+=com.nope.Missing"], "mxmlc", {})


@reg("frames-dup")
def b_frames_dup(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-frames.frame+=fr1,Solo", "-frames.frame+=fr1,Solo"],
            "mxmlc", {})


@reg("rsl-force-missing")
def b_rsl_force_missing(rng):
    files, main, argv, tool, opts = V2.b_rsl_factory_force(rng)
    argv = [a for a in argv
            if not a.startswith("-runtime-shared-library-settings")]
    argv.append("-runtime-shared-library-settings.force-rsls+=libs/nope.swc")
    return (files, main, argv, tool, opts)


@reg("locale-token-missing")
def b_locale_token_missing(rng):
    return ({"Solo.as": V.SOLO_AS}, "Solo.as",
            ["-locale=en_US",
             "-compiler.library-path+=libs/{locale}/nope.swc"],
            "mxmlc", {})
