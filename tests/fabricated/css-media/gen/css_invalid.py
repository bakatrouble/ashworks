"""Invalid CSS case builders, each aiming at one diagnostic or branch."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import random as _random


NS_S = '@namespace s "library://ns.adobe.com/flex/spark";'


def b_unclosed(rng: _random.Random) -> tuple:
    return ({"Main.css": "s|Button { color: red;\n"}, "Main.css", [])


def b_stray(rng: _random.Random) -> tuple:
    return ({"Main.css": "s|Button { color: red; } }\n@@@\n"}, "Main.css", [])


def b_charset(rng: _random.Random) -> tuple:
    body = ('@charset "bogus-charset-xyz";\n'
            "global { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_undecl_ns(rng: _random.Random) -> tuple:
    body = ("zz|Button { color: red; }\n"
            "global { color: blue; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_bad_cond(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            's|Button[depth="3"] { color: red; }\n')
    return ({"Main.css": body}, "Main.css", [])


def b_bad_pseudo(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            "s|Button::before { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_bad_pseudo2(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            "s|Button:hover( { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_child_comb(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            "s|Panel > s|Button { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_classref_unquoted(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            "s|Button { skin-class: ClassReference(spark.skins.ButtonSkin); }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_classref_empty(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            "s|Button { skin-class: ClassReference(); }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_propref_nodoc(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            's|Button { color: PropertyReference("myProp"); }\n')
    return ({"Main.css": body}, "Main.css", [])


def b_embed_missing(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            's|Button { icon: Embed("nope.png"); }\n')
    return ({"Main.css": body}, "Main.css", [])


def b_fontface_nosrc(rng: _random.Random) -> tuple:
    body = ("@font-face {\n"
            '  fontFamily: "NoSrcFace";\n'
            "}\n"
            "global { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_fontface_missing(rng: _random.Random) -> tuple:
    body = ("@font-face {\n"
            '  src: url("gone.ttf");\n'
            '  fontFamily: "GoneFace";\n'
            "}\n"
            "global { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_media_bogus(rng: _random.Random) -> tuple:
    body = ("@media (bogus-feature: 3) {\n"
            "  global { color: red; }\n"
            "}\n")
    return ({"Main.css": body}, "Main.css", [])


def b_import_missing(rng: _random.Random) -> tuple:
    body = ('@import "missing-other.css";\n'
            "global { color: red; }\n")
    return ({"Main.css": body}, "Main.css", [])


def b_fontface_multisrc(rng: _random.Random) -> tuple:
    body = "\n".join([
        "@font-face {",
        '  src: local("Arial"), url("f.ttf");',
        '  fontFamily: "MultiFace";',
        "}",
        "global { color: red; }",
    ])
    return ({"Main.css": body + "\n", "f.ttf": "TTF"}, "Main.css", [])


def b_unused_selector(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S,
        "s|NoSuchThing { color: red; }",
        "s|Button { color: blue; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_propref_mxml(rng: _random.Random) -> tuple:
    mxml = ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"\n'
            '    xmlns:s="library://ns.adobe.com/flex/spark">\n'
            "  <fx:Style>\n"
            '    @namespace s "library://ns.adobe.com/flex/spark";\n'
            '    s|Button { color: PropertyReference("myColor"); }\n'
            "  </fx:Style>\n"
            '  <s:Button label="Hi"/>\n'
            "</s:Application>\n")
    return ({"Main.mxml": mxml}, "Main.mxml", [])


def b_str_unclosed(rng: _random.Random) -> tuple:
    body = NS_S + '\ns|Button { content: "abc; }\n'
    return ({"Main.css": body}, "Main.css", [])


def b_value_bad(rng: _random.Random) -> tuple:
    body = NS_S + "\ns|Button { color: 12pxx; }\n"
    return ({"Main.css": body}, "Main.css", [])


def b_atrule_bogus(rng: _random.Random) -> tuple:
    body = NS_S + "\n@bogus foo;\n"
    return ({"Main.css": body}, "Main.css", [])


def b_mxml_style_err(rng: _random.Random) -> tuple:
    mxml = ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"\n'
            '    xmlns:s="library://ns.adobe.com/flex/spark">\n'
            "  <fx:Style>\n"
            "    s|Button { color: ; }\n"
            "  </fx:Style>\n"
            "  <s:Button label=\"Hi\"/>\n"
            "</s:Application>\n")
    return ({"Main.mxml": mxml}, "Main.mxml", [])


def b_qual_universal(rng: _random.Random) -> tuple:
    body = NS_S + "\ns|* { color: red; }\n"
    return ({"Main.css": body}, "Main.css", [])


def b_mxml_import(rng: _random.Random) -> tuple:
    mxml = ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"\n'
            '    xmlns:s="library://ns.adobe.com/flex/spark">\n'
            "  <fx:Style>\n"
            '    @namespace s "library://ns.adobe.com/flex/spark";\n'
            '    @import "inc.css";\n'
            "    s|Button { color: red; }\n"
            "  </fx:Style>\n"
            '  <s:Button label="Hi"/>\n'
            "</s:Application>\n")
    return ({"Main.mxml": mxml, "inc.css": "global { font-size: 9px; }\n"},
            "Main.mxml", [])


def b_media_unclosed(rng: _random.Random) -> tuple:
    body = NS_S + '\n@media (os-platform: "WIN") {\n s|Button { color: red; }\n'
    return ({"Main.css": body}, "Main.css", [])


def b_escape(rng: _random.Random) -> tuple:
    body = NS_S + '\ns|Button { content: "\\41\\42"; }\n'
    return ({"Main.css": body}, "Main.css", [])


BUILDERS = {
    "unclosed": b_unclosed,
    "stray": b_stray,
    "charset": b_charset,
    "undecl-ns": b_undecl_ns,
    "bad-cond": b_bad_cond,
    "bad-pseudo": b_bad_pseudo,
    "bad-pseudo2": b_bad_pseudo2,
    "child-comb": b_child_comb,
    "classref-unquoted": b_classref_unquoted,
    "classref-empty": b_classref_empty,
    "propref-nodoc": b_propref_nodoc,
    "embed-missing": b_embed_missing,
    "fontface-nosrc": b_fontface_nosrc,
    "fontface-missing": b_fontface_missing,
    "fontface-multisrc": b_fontface_multisrc,
    "unused-selector": b_unused_selector,
    "propref-mxml": b_propref_mxml,
    "str-unclosed": b_str_unclosed,
    "value-bad": b_value_bad,
    "atrule-bogus": b_atrule_bogus,
    "qual-universal": b_qual_universal,
    "mxml-import": b_mxml_import,
    "media-unclosed": b_media_unclosed,
    "escape": b_escape,
    "media-bogus": b_media_bogus,
    "import-missing": b_import_missing,
    "mxml-style-err": b_mxml_style_err,
}
