"""FXG case builders (valid variants incl. v1.0, plus invalid FXG inputs)."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import random as _random


def _app(tag: str) -> str:
    return ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"\n'
            '    xmlns:s="library://ns.adobe.com/flex/spark"\n'
            '    xmlns:f="fxg.views.*">\n'
            "  <%s/>\n"
            "</s:Application>\n" % tag)


def b_fxg(rng: _random.Random, variant: int = 0, version: str = "2.0") -> tuple:
    from assets import fxg_doc  # noqa: E402
    name = "x%d" % variant
    files = {"Main.mxml": _app("f:" + name),
             "fxg/views/%s.fxg" % name: fxg_doc(variant).replace('version="2.0"',
                                                                'version="%s"' % version)}
    if variant == 10 or variant == 17 or variant == 23:
        files["fxg/views/a.png"] = "PNG"
    return (files, "Main.mxml", ["-source-path=."])


def b_fxg_v1(rng: _random.Random, variant: int = 0) -> tuple:
    extra = ""
    if variant == 1:
        extra = ('<TextGraphic fontFamily="Verdana" fontSize="14" fontWeight="bold" '
                 'color="#112233" textAlign="center" direction="ltr">'
                 '<content><p textIndent="5"><span>indented</span></p></content></TextGraphic>')
    elif variant == 2:
        extra = ('<Group rotation="10" blendMode="screen" alpha="0.8">'
                 '<Ellipse x="20" y="20" width="40" height="20">'
                 '<fill><SolidColor color="#00FF00"/></fill></Ellipse></Group>')
    body = ('<Graphic xmlns="http://ns.adobe.com/fxg/2008" version="1.0">'
            '<Rect x="10" y="10" width="40" height="40">'
            '<fill><SolidColor color="#FF0000"/></fill>'
            "</Rect>"
            '<TextGraphic fontFamily="Verdana"><content><p><span>v1 %d</span></p></content></TextGraphic>'
            "%s</Graphic>" % (variant, extra))
    name = "v%d" % variant
    files = {"Main.mxml": _app("f:" + name), "fxg/views/%s.fxg" % name: body}
    return (files, "Main.mxml", ["-source-path=."])


def b_fxg_bad_xml(rng: _random.Random) -> tuple:
    files = {"Main.mxml": _app("f:bad"),
             "fxg/views/bad.fxg": "<Graphic><Rect></Graphic>"}
    return (files, "Main.mxml", ["-source-path=."])


def b_fxg_bad_elem(rng: _random.Random) -> tuple:
    files = {"Main.mxml": _app("f:bad2"),
             "fxg/views/bad2.fxg": ('<Graphic xmlns="http://ns.adobe.com/fxg/2008" version="2.0">'
                                    "<Blorp/><Rect/></Graphic>")}
    return (files, "Main.mxml", ["-source-path=."])


def b_fxg_bad_attr(rng: _random.Random) -> tuple:
    files = {"Main.mxml": _app("f:bad3"),
             "fxg/views/bad3.fxg": ('<Graphic xmlns="http://ns.adobe.com/fxg/2008" version="2.0">'
                                    '<Rect bogusAttr="1"/></Graphic>')}
    return (files, "Main.mxml", ["-source-path=."])


def b_fxg_bad_ver(rng: _random.Random) -> tuple:
    files = {"Main.mxml": _app("f:bad4"),
             "fxg/views/bad4.fxg": ('<Graphic xmlns="http://ns.adobe.com/fxg/2008" version="9.9">'
                                    "<Rect/></Graphic>")}
    return (files, "Main.mxml", ["-source-path=."])


BUILDERS = {
    "fxg": b_fxg,
    "fxg-v1": b_fxg_v1,
    "fxg-bad-xml": b_fxg_bad_xml,
    "fxg-bad-elem": b_fxg_bad_elem,
    "fxg-bad-attr": b_fxg_bad_attr,
    "fxg-bad-ver": b_fxg_bad_ver,
}
