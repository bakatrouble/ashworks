#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Shared scaffolding for the fabricated-mxml valid-case generators."""
from __future__ import annotations

import json
from pathlib import Path

MX_MXNS = "library://ns.adobe.com/flex/mx"
FX = "http://ns.adobe.com/mxml/2009"
S = "library://ns.adobe.com/flex/spark"
MX2006 = "http://www.adobe.com/2006/mxml"

HDR_SPARK = (
    '<?xml version="1.0" encoding="utf-8"?>\n'
    f'<s:Application xmlns:fx="{FX}" xmlns:s="{S}" xmlns:mx="{MX_MXNS}">\n'
)
HDR_MX = (
    '<?xml version="1.0" encoding="utf-8"?>\n'
    f'<mx:Application xmlns:fx="{FX}" xmlns:s="{S}" xmlns:mx="{MX_MXNS}" layout="absolute">\n'
)


def app(body: str, mx: bool = False) -> str:
    hdr = HDR_MX if mx else HDR_SPARK
    root = "mx:Application" if mx else "s:Application"
    return f"{hdr}{body}</{root}>\n"


def script_body() -> str:
    return (
        "<fx:Script><![CDATA[\n"
        "            import mx.events.FlexEvent;\n"
        "            [Bindable] public var greeting:String = 'hello';\n"
        "            [Bindable] public var count:int = 3;\n"
        "            [Bindable] public var items:Array = ['a', 'b', 'c'];\n"
        "            public function shout():String { return greeting.toUpperCase(); }\n"
        "            protected function onClick(event:MouseEvent):void { count++; }\n"
        "        ]]></fx:Script>\n"
    )


def metadata_block() -> str:
    return (
        "<fx:Metadata>\n"
        "            [Event(name='ready', type='flash.events.Event')]\n"
        "            [SkinState('normal')] [SkinState('disabled')]\n"
        "        </fx:Metadata>\n"
    )


def case(root: Path, cid: str, files: dict[str, str], extra_args: list[str] | None = None) -> None:
    d = root / cid
    d.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        dest = d / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(text, encoding="utf-8")
    (d / "case.json").write_text(
        json.dumps({"id": cid, "main": "Main.mxml", "extra_args": extra_args or []}, indent=1),
        encoding="utf-8",
    )


def _png_chunk(ctype: bytes, payload: bytes) -> bytes:
    import struct
    import zlib

    return (struct.pack(">I", len(payload)) + ctype + payload
            + struct.pack(">I", zlib.crc32(ctype + payload) & 0xFFFFFFFF))


def make_dot_png() -> bytes:
    import struct
    import zlib

    ihdr = struct.pack(">IIBBBBB", 2, 2, 8, 2, 0, 0, 0)
    raw = b"".join(b"\x00\xff\x00\x00" * 2 for _ in range(2))
    idat = zlib.compress(raw)
    return (b"\x89PNG\r\n\x1a\n" + _png_chunk(b"IHDR", ihdr)
            + _png_chunk(b"IDAT", idat) + _png_chunk(b"IEND", b""))


DOT_PNG = make_dot_png()
