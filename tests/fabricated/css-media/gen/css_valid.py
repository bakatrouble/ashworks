"""Valid CSS case builders: selectors, namespaces, @media, @font-face, etc."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import random as _random

NS_S = '@namespace s "library://ns.adobe.com/flex/spark";'
NS_MX = '@namespace mx "library://ns.adobe.com/flex/mx";'
NS_DEF = '@namespace "library://ns.adobe.com/flex/spark";'


def b_selectors(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S, NS_MX,
        "s|Button { color: red; font-size: 12px; }",
        ".myClass { background-color: #00FF00; color: #112233; }",
        "#myId { border-color: blue; border-thickness: 2; }",
        "s|Panel .innerLabel { font-weight: bold; }",
        "mx|Button, s|Button { corner-radius: 4; }",
        "global { modal-transparency: 0.5; }",
        "s|Label { font-family: Verdana; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_pseudo(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S, NS_MX,
        "s|Button:up { color: #111111; }",
        "s|Button:over { color: #222222; }",
        "s|Button:down { color: #333333; }",
        "s|Button:disabled { color: #999999; }",
        "s|Button:selected { color: #444444; }",
        "mx|Button:up, mx|Button:over { font-size: 10px; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_namespaces(rng: _random.Random) -> tuple:
    body = "\n".join([
        '@namespace s "library://ns.adobe.com/flex/spark";',
        '@namespace mx "library://ns.adobe.com/flex/mx";',
        '@namespace fx "http://ns.adobe.com/mxml/2009";',
        '@namespace "library://ns.adobe.com/flex/spark";',
        "Button { color: red; }",
        "s|Button { color: green; }",
        "mx|Button { color: blue; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_media(rng: _random.Random) -> tuple:
    plats = ["WIN", "MAC", "UNIX"]
    p = plats[rng.randrange(len(plats))]
    body = "\n".join([
        NS_S,
        '@media (os-platform: "%s") {' % p,
        "  s|Button { color: #FF0000; font-size: 14px; }",
        "  .platClass { background-color: white; }",
        "}",
        "s|Button { color: black; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_fontface_url(rng: _random.Random) -> tuple:
    body = "\n".join([
        "@font-face {",
        '  src: url("f.ttf");',
        '  fontFamily: "CaseFace%d";' % rng.randrange(1000),
        "  fontWeight: bold;",
        "  fontStyle: italic;",
        "  advancedAntiAliasing: true;",
        "}",
        "global { color: red; }",
    ])
    return ({"Main.css": body + "\n", "f.ttf": "TTF"}, "Main.css", [])


def b_fontface_local(rng: _random.Random) -> tuple:
    body = "\n".join([
        "@font-face {",
        '  src: local("Arial");',
        '  fontFamily: "LocalFace%d";' % rng.randrange(1000),
        "}",
        "global { color: red; font-family: Arial; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_classref(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S,
        's|Button { skin-class: ClassReference("spark.skins.spark.ButtonSkin"); }',
        's|Label { background-color: ClassReference(null); }',
        '.c { color: ClassReference("mx.skins.ProgrammaticSkin"); }',
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_embedcss(rng: _random.Random) -> tuple:
    idx = rng.randrange(1000)
    body = "\n".join([
        NS_S,
        's|Button { icon: Embed("a.png"); }',
        's|ToggleButton { icon: Embed(source="b.jpg"); }',
        '.c%d { background-image: Embed("c.gif"); }' % idx,
    ])
    files = {"Main.css": body + "\n", "a.png": "PNG",
             "b.jpg": "JPG", "c.gif": "GIF"}
    return (files, "Main.css", [])


def b_units(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S,
        "s|Button {",
        "  font-size: 12px;",
        "  padding-top: 3;",
        "  opacity: 0.75;",
        "  color: rgb(255, 0, 128);",
        '  font-family: "Verdana", sans-serif;',
        "  enabled: true;",
        "  visible: false;",
        "  corner-radius: 4px;",
        "  background-alpha: 0.5;",
        "}",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_fontface_ur(rng: _random.Random) -> tuple:
    body = "\n".join([
        "@font-face {",
        '  src: url("f.ttf");',
        '  fontFamily: "UrFace";',
        "  unicodeRange: U+0020-U+007E;",
        "}",
        "global { color: red; }",
    ])
    return ({"Main.css": body + "\n", "f.ttf": "TTF"}, "Main.css", [])


def b_universal(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S,
        "* { color: red; }",
        "s|Panel * { font-size: 10px; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_import_valid(rng: _random.Random) -> tuple:
    return ({"Main.css": '@import "inc.css";\nglobal { color: red; }\n',
             "inc.css": "global { font-size: 12px; }\n"}, "Main.css", [])


def b_media_multi(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S,
        '@media (os-platform: "WIN") and (lcd-font-smoothing: true) {',
        "  s|Button { color: red; }",
        "}",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_fontface_local_attrs(rng: _random.Random) -> tuple:
    body = "\n".join([
        "@font-face {",
        '  src: local("Arial");',
        '  fontFamily: "LocW";',
        "  fontWeight: bold;",
        "  fontStyle: italic;",
        "}",
        "global { color: red; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_mxml_fontface(rng: _random.Random) -> tuple:
    mxml = ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"\n'
            '    xmlns:s="library://ns.adobe.com/flex/spark">\n'
            "  <fx:Style>\n"
            '    @namespace s "library://ns.adobe.com/flex/spark";\n'
            "    @font-face { src: url(\"f.ttf\"); fontFamily: \"MfFace\"; }\n"
            "    s|Button { font-family: MfFace; "
            'skin-class: ClassReference("spark.skins.spark.ButtonSkin"); }\n'
            "  </fx:Style>\n"
            '  <s:Button label="Hi"/>\n'
            "</s:Application>\n")
    return ({"Main.mxml": mxml, "f.ttf": "TTF"}, "Main.mxml", [])


def b_charset_valid(rng: _random.Random) -> tuple:
    body = '@charset "utf-8";\nglobal { color: red; }\n'
    return ({"Main.css": body}, "Main.css", [])


def b_dup_selector(rng: _random.Random) -> tuple:
    body = "\n".join([
        NS_S,
        "s|Button { color: red; }",
        "s|Button { color: blue; }",
    ])
    return ({"Main.css": body + "\n"}, "Main.css", [])


def b_mxmlstyle(rng: _random.Random) -> tuple:
    mxml = ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"\n'
            '    xmlns:s="library://ns.adobe.com/flex/spark">\n'
            "  <fx:Style>\n"
            "    @namespace s \"library://ns.adobe.com/flex/spark\";\n"
            "    s|Button { color: #123456; font-size: 13px; }\n"
            "    .mxmlClass { background-color: white; }\n"
            "    s|Panel s|Button { font-weight: bold; }\n"
            "  </fx:Style>\n"
            "  <s:Button label=\"Hi\"/>\n"
            "</s:Application>\n")
    return ({"Main.mxml": mxml}, "Main.mxml", [])


BUILDERS = {
    "selectors": b_selectors,
    "pseudo": b_pseudo,
    "namespaces": b_namespaces,
    "media": b_media,
    "fontface-url": b_fontface_url,
    "fontface-local": b_fontface_local,
    "classref": b_classref,
    "embedcss": b_embedcss,
    "units": b_units,
    "mxmlstyle": b_mxmlstyle,
    "mxml-fontface": b_mxml_fontface,
    "fontface-ur": b_fontface_ur,
    "fontface-local-attrs": b_fontface_local_attrs,
    "universal": b_universal,
    "import-valid": b_import_valid,
    "media-multi": b_media_multi,
    "charset-valid": b_charset_valid,
    "dup-selector": b_dup_selector,
}
