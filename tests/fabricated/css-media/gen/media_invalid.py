"""Invalid embed case builders, each aiming at one diagnostic or branch."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import random as _random


def _wrap(cls: str, members: str) -> str:
    return ("package {\nimport flash.display.Sprite;\n"
            "public class %s extends Sprite {\n%s\n"
            "public function %s() {}\n}\n}\n" % (cls, members, cls))


def _as(members: str, extra: dict | None = None) -> tuple:
    files = {"Main.as": _wrap("Main", members)}
    if extra:
        files.update(extra)
    return (files, "Main.as", [])


def b_missing_file(rng: _random.Random) -> tuple:
    return _as('[Embed(source="nope.png")]\npublic var A:Class;')


def b_bad_mime(rng: _random.Random) -> tuple:
    return _as('[Embed(source="a.png", mimeType="bogus/type")]\npublic var A:Class;',
               {"a.png": "PNG"})


def b_bad_attr(rng: _random.Random) -> tuple:
    return _as('[Embed(source="a.png", bogusAttr="1")]\npublic var A:Class;',
               {"a.png": "PNG"})


def b_sym_missing(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.swf", symbol="NoSuch")]\npublic var A:Class;',
               {"s.swf": "SWF1"})


def b_sym_plus_font(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.swf", symbol="SymOne", fontName="F")]\npublic var A:Class;',
               {"s.swf": "SWF1"})


def b_src_plus_sys(rng: _random.Random) -> tuple:
    return _as('[Embed(source="f.ttf", systemFont="Arial", fontName="F")]\npublic var A:Class;',
               {"f.ttf": "TTF"})


def b_cff_otf(rng: _random.Random) -> tuple:
    return _as('[Embed(source="f.ttf", fontName="BadFace", mimeType="application/x-font")]\n'
               'public var A:Class;', {"f.ttf": "GARBAGEFONT"})


def b_skin_missing(rng: _random.Random) -> tuple:
    return _as('[Embed(skinClass="skins.NoSkin")]\npublic var S:Class;')


def b_skin_with_src(rng: _random.Random) -> tuple:
    skin = ("package skins {\nimport flash.display.Sprite;\n"
            "public class PlainSkin extends Sprite {\n"
            "public function PlainSkin() {}\n}\n}\n")
    return _as('[Embed(source="a.png", skinClass="skins.PlainSkin")]\npublic var S:Class;',
               {"a.png": "PNG", "skins/PlainSkin.as": skin})


def b_png_trunc(rng: _random.Random) -> tuple:
    return _as('[Embed(source="t.png")]\npublic var A:Class;', {"t.png": "TRUNCPNG"})


def b_jpg_trunc(rng: _random.Random) -> tuple:
    return _as('[Embed(source="t.jpg")]\npublic var A:Class;', {"t.jpg": "TRUNCJPG"})


def b_mp3_trunc(rng: _random.Random) -> tuple:
    return _as('[Embed(source="t.mp3")]\npublic var A:Class;', {"t.mp3": "TRUNCMP3"})


def b_mp3_garbage(rng: _random.Random) -> tuple:
    return _as('[Embed(source="t.mp3")]\npublic var A:Class;', {"t.mp3": "MP3GARBAGE"})


def b_font_ur_bad(rng: _random.Random) -> tuple:
    return _as('[Embed(source="f.ttf", fontName="Ub", mimeType="application/x-font", '
               'unicodeRange="bogus")]\npublic var F:Class;', {"f.ttf": "TTF"})


def b_svg_img_missing(rng: _random.Random) -> tuple:
    return _as('[Embed(source="v.svg")]\npublic var A:Class;',
               {"v.svg": ('<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">'
                          '<image x="1" y="1" width="8" height="8" '
                          'xlink:href="gone.png" '
                          'xmlns:xlink="http://www.w3.org/1999/xlink"/></svg>')})


def b_svg_bad(rng: _random.Random) -> tuple:
    return _as('[Embed(source="v.svg")]\npublic var A:Class;',
               {"v.svg": "<svg><rect></svg>"})


def b_xml_bad(rng: _random.Random) -> tuple:
    return _as('[Embed(source="e.xml", mimeType="text/xml")]\npublic var X:Class;',
               {"e.xml": "<root><a></root>"})


def b_pbj0(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.pbj", mimeType="application/x-pbj")]\npublic var P:Class;',
               {"s.pbj": "PBJ0"})


def b_pbj1(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.pbj", mimeType="application/x-pbj")]\npublic var P:Class;',
               {"s.pbj": "PBJ1"})


def b_bin_nomime(rng: _random.Random) -> tuple:
    return _as('[Embed(source="d.bin")]\npublic var D:Class;',
               {"d.bin": "BIN:hello"})


def b_swf_font_missing(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.swf", fontName="Nope")]\npublic var A:Class;',
               {"s.swf": "SWF1"})


def b_sym_plus_weight(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.swf", symbol="SymOne", fontWeight="bold")]\npublic var A:Class;',
               {"s.swf": "SWF1"})


def b_sym_plus_style(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.swf", symbol="SymOne", fontStyle="italic")]\npublic var A:Class;',
               {"s.swf": "SWF1"})


def b_scalegrid_bad(rng: _random.Random) -> tuple:
    return _as('[Embed(source="s.swf", symbol="SymOne", scaleGridTop="xx")]\npublic var A:Class;',
               {"s.swf": "SWF1"})


BUILDERS = {
    "missing-file": b_missing_file,
    "bad-mime": b_bad_mime,
    "bad-attr": b_bad_attr,
    "sym-missing": b_sym_missing,
    "sym-plus-font": b_sym_plus_font,
    "src-plus-sys": b_src_plus_sys,
    "cff-otf": b_cff_otf,
    "skin-missing": b_skin_missing,
    "skin-with-src": b_skin_with_src,
    "png-trunc": b_png_trunc,
    "jpg-trunc": b_jpg_trunc,
    "mp3-trunc": b_mp3_trunc,
    "mp3-garbage": b_mp3_garbage,
    "font-ur-bad": b_font_ur_bad,
    "svg-img-missing": b_svg_img_missing,
    "svg-bad": b_svg_bad,
    "xml-bad": b_xml_bad,
    "pbj0": b_pbj0,
    "pbj1": b_pbj1,
    "bin-nomime": b_bin_nomime,
    "swf-font-missing": b_swf_font_missing,
    "sym-plus-weight": b_sym_plus_weight,
    "sym-plus-style": b_sym_plus_style,
    "scalegrid-bad": b_scalegrid_bad,
}
