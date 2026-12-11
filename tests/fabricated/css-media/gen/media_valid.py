"""Valid media-transcoder case builders ([Embed] over tiny fabricated assets)."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import random as _random


def _wrap(cls: str, members: str, extra: str = "") -> str:
    return ("package {\nimport flash.display.Sprite;\n"
            "public class %s extends Sprite {\n%s\n"
            "public function %s() {}\n}\n}\n%s" % (cls, members, cls, extra))


def _files(main_as: str, files: dict) -> tuple:
    files = dict(files)
    files[main_as] = files.pop("MAIN")
    return (files, main_as, [])


def b_img(rng: _random.Random) -> tuple:
    body = ('[Embed(source="a.png")]\npublic var ImgP:Class;\n'
            '[Embed(source="b.jpg")]\npublic var ImgJ:Class;\n'
            '[Embed(source="c.gif")]\npublic var ImgG:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body),
                              "a.png": "PNG", "b.jpg": "JPG", "c.gif": "GIF"})


def b_svg(rng: _random.Random, variant: int = 0) -> tuple:
    body = '[Embed(source="v.svg")]\npublic var Svg:Class;'
    files = {"MAIN": _wrap("Main", body), "v.svg": ("SVG%d" % variant)}
    if variant == 17:
        files["a.png"] = "PNG"
    return _files("Main.as", files)


def b_mp3(rng: _random.Random) -> tuple:
    body = ('[Embed(source="m.mp3")]\npublic var Mp3:Class;\n'
            '[Embed(source="m.mp3", mimeType="audio/mpeg")]\npublic var Mp3b:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "m.mp3": "MP3"})


def b_font_file(rng: _random.Random) -> tuple:
    body = ('[Embed(source="f.ttf", fontName="FileFace", '
            'mimeType="application/x-font", unicodeRange="U+0020-U+007E")]\n'
            'public var F1:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "f.ttf": "TTF"})


def b_font_sys(rng: _random.Random) -> tuple:
    body = ('[Embed(systemFont="Arial", fontName="SysFace", '
            'mimeType="application/x-font")]\npublic var F2:Class;\n'
            '[Embed(systemFont="Arial", fontName="SysFaceB", '
            'mimeType="application/x-font", fontWeight="bold", '
            'fontStyle="italic")]\npublic var F3:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body)})


def b_font_cff(rng: _random.Random) -> tuple:
    body = ('[Embed(source="f.ttf", fontName="CffFace", '
            'mimeType="application/x-font", embedAsCFF="true")]\npublic var F1:Class;\n'
            '[Embed(source="f.ttf", fontName="CffFace2", '
            'mimeType="application/x-font", embedAsCFF="false", '
            'advancedAntiAliasing="true")]\npublic var F2:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "f.ttf": "TTF"})


def b_swf_sym(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.swf", symbol="SymOne")]\npublic var S1:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.swf": "SWF1"})


def b_swf_plain(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.swf")]\npublic var S2:Class;\n'
            '[Embed(source="s.swf", mimeType="application/x-shockwave-flash")]\n'
            'public var S3:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.swf": "SWF1"})


def b_swf_scale(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.swf", symbol="SymOne", scaleGridTop="2", '
            'scaleGridLeft="2", scaleGridBottom="18", scaleGridRight="18")]\n'
            'public var S1:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.swf": "SWF1"})


def b_swf_multi(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.swf", symbol="SymA")]\npublic var A:Class;\n'
            '[Embed(source="s.swf", symbol="SymB")]\npublic var B:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.swf": "SWF2"})


def b_data(rng: _random.Random) -> tuple:
    body = ('[Embed(source="d.bin", mimeType="application/octet-stream")]\n'
            'public var D:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body),
                              "d.bin": "BIN:hello-bytes-data-1234"})


def b_xml(rng: _random.Random) -> tuple:
    body = ('[Embed(source="d.xml", mimeType="application/octet-stream")]\n'
            'public var D:Class;\n'
            '[Embed(source="e.xml", mimeType="text/xml")]\npublic var X:Class;')
    xml1 = '<data><item id="1">hi</item></data>'
    xml2 = '<root><a x="1"/><b>y</b></root>'
    return _files("Main.as", {"MAIN": _wrap("Main", body),
                              "d.xml": xml1, "e.xml": xml2})


def b_skin_plain(rng: _random.Random) -> tuple:
    main = _wrap("Main", '[Embed(skinClass="skins.PlainSkin")]\npublic var S:Class;')
    skin = ("package skins {\nimport flash.display.Sprite;\n"
            "public class PlainSkin extends Sprite {\n"
            "public function PlainSkin() {}\n}\n}\n")
    return ({"Main.as": main, "skins/PlainSkin.as": skin}, "Main.as", [])


def b_skin_full(rng: _random.Random) -> tuple:
    main = _wrap("Main", '[Embed(skinClass="skins.FullSkin")]\npublic var S:Class;')
    skin = ("package skins {\nimport flash.display.Sprite;\n"
            "import flash.display.DisplayObject;\n"
            "import flash.geom.Rectangle;\n"
            "import mx.core.IFlexDisplayObject;\n"
            "public class FullSkin extends Sprite implements IFlexDisplayObject {\n"
            "public function get measuredWidth():Number { return 10; }\n"
            "public function get measuredHeight():Number { return 10; }\n"
            "public function move(x:Number, y:Number):void {}\n"
            "public function setActualSize(w:Number, h:Number):void {}\n"
            "public function FullSkin() {}\n}\n}\n")
    return ({"Main.as": main, "skins/FullSkin.as": skin}, "Main.as", [])


def b_font_otf(rng: _random.Random) -> tuple:
    body = ('[Embed(source="f.otf", fontName="OtfFace", '
            'mimeType="application/x-font")]\npublic var F1:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "f.otf": "TTF_AS_OTF"})


def b_pbj(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.pbj", mimeType="application/x-pbj")]\n'
            'public var P:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.pbj": "PBJREAL"})


def b_img_large(rng: _random.Random) -> tuple:
    body = ('[Embed(source="big.png")]\npublic var Big:Class;\n'
            '[Embed(source="alp.png")]\npublic var Alp:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body),
                              "big.png": "PNG64", "alp.png": "PNGA"})


def b_xml_default(rng: _random.Random) -> tuple:
    body = '[Embed(source="e.xml")]\npublic var X:Class;'
    return _files("Main.as", {"MAIN": _wrap("Main", body),
                              "e.xml": "<root><a x=\"1\"/><b>y</b></root>"})


def b_swf_v6(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.swf", symbol="SymSix")]\npublic var S6:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.swf": "SWF6"})


def b_mp3_stereo(rng: _random.Random) -> tuple:
    body = ('[Embed(source="s.mp3")]\npublic var St:Class;\n'
            '[Embed(source="s.mp3", mimeType="audio/mpeg")]\npublic var St2:Class;')
    return _files("Main.as", {"MAIN": _wrap("Main", body), "s.mp3": "MP3STEREO"})


def b_img_gray(rng: _random.Random) -> tuple:
    body = '[Embed(source="g.png")]\npublic var G:Class;'
    return _files("Main.as", {"MAIN": _wrap("Main", body), "g.png": "PNGGRAY"})


def b_css_sym(rng: _random.Random) -> tuple:
    body = ('@namespace s "library://ns.adobe.com/flex/spark";\n'
            's|Button { skin: Embed(source="s.swf", symbol="SymOne"); }\n')
    return ({"Main.css": body, "s.swf": "SWF1"}, "Main.css", [])


BUILDERS = {
    "img": b_img,
    "img-large": b_img_large,
    "img-gray": b_img_gray,
    "mp3": b_mp3,
    "font-file": b_font_file,
    "font-sys": b_font_sys,
    "font-cff": b_font_cff,
    "font-otf": b_font_otf,
    "swf-sym": b_swf_sym,
    "swf-plain": b_swf_plain,
    "swf-v6": b_swf_v6,
    "mp3-stereo": b_mp3_stereo,
    "swf-scale": b_swf_scale,
    "swf-multi": b_swf_multi,
    "data": b_data,
    "xml": b_xml,
    "xml-default": b_xml_default,
    "pbj": b_pbj,
    "skin-plain": b_skin_plain,
    "skin-full": b_skin_full,
    "css-sym": b_css_sym,
}
