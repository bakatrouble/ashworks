"""Deterministic minimal SWF inputs for TagDecoder/ActionDecoder coverage.

# /// script
# requires-python = ">=3.11"
# ///
Writes uncompressed FWS files with small, valid tag streams. Bodies are
kept minimal but structurally consistent so Java decoders enter their
tag-specific branches. No fixture/fingerprint files are touched.
"""
from __future__ import annotations

import pathlib
import struct
import sys


def bits(values: list[tuple[int, int]]) -> bytes:
    out = bytearray()
    acc = 0
    used = 0
    for value, width in values:
        for i in reversed(range(width)):
            acc = (acc << 1) | ((value >> i) & 1)
            used += 1
            if used == 8:
                out.append(acc)
                acc = 0
                used = 0
    if used:
        out.append(acc << (8 - used))
    return bytes(out)


def rect(x0=0, y0=0, x1=320, y1=240) -> bytes:
    n = max(x0.bit_length(), y0.bit_length(), x1.bit_length(), y1.bit_length(), 1)
    return bits([(n, 5), (x0, n), (x1, n), (y0, n), (y1, n)])


def tag(code: int, body: bytes = b"") -> bytes:
    n = len(body)
    header = (code << 6) | (0x3F if n >= 63 else n)
    out = struct.pack("<H", header)
    if n >= 63:
        out += struct.pack("<I", n)
    return out + body


def string(value: str) -> bytes:
    return value.encode() + b"\x00"


def end() -> bytes:
    return tag(0)


def swf(tags: bytes, version: int = 8) -> bytes:
    body = rect() + struct.pack("<H", 0x0C00) + struct.pack("<H", 1) + tags
    return b"FWS" + bytes([version]) + struct.pack("<I", len(body) + 8) + body


def push_str(value: str) -> bytes:
    payload = b"\x00" + string(value)
    return b"\x96" + struct.pack("<H", len(payload)) + payload


def push_int(value: int) -> bytes:
    payload = b"\x07" + struct.pack("<i", value)
    return b"\x96" + struct.pack("<H", len(payload)) + payload


def export(name: str, char_id: int) -> bytes:
    return tag(56, struct.pack("<H", 1) + struct.pack("<H", char_id) + string(name))


def sprite(char_id: int, actions: bytes) -> bytes:
    inner = tag(12, actions) + end()
    return tag(39, struct.pack("<H", char_id) + struct.pack("<H", 1) + inner)


def build_actions() -> bytes:
    actions = b"".join([
        push_str("hello"), b"\x26",          # Push string, Trace
        b"\x04", b"\x0A", b"\x0B",           # NextFrame, Add, Subtract
        push_int(7), push_int(3), b"\x10",    # Multiply
        b"\x17", b"\x4C",                    # Not, Duplicate
        b"\x00",                              # End action
    ])
    return swf(
        tag(12, actions) + sprite(1, actions) + export("ActionsSprite", 1) + tag(1) + end()
    )


def build_text() -> bytes:
    font = tag(
        48,
        struct.pack("<H", 2) + b"\x00" + struct.pack("<H", 1)
        + string("TestFont") + b"\x00" * 8,
    )
    text = tag(11, struct.pack("<H", 3) + rect(0, 0, 100, 20) + struct.pack("<H", 0) * 4 + b"\x00")
    edit = tag(37, struct.pack("<H", 4) + rect(0, 0, 80, 20) + string("field") + b"\x00" * 16)
    button = tag(34, struct.pack("<H", 5) + b"\x00" + struct.pack("<H", 0) + struct.pack("<H", 0) + end())
    return swf(font + text + edit + button + export("TextSprite", 3) + tag(1) + end())


def build_media() -> bytes:
    lossless = tag(21, struct.pack("<H", 6) + b"\x03" + struct.pack("<HH", 2, 2) + b"\x00" * 16)
    jpeg2 = tag(21, struct.pack("<H", 7) + b"\xff\xd8\xff\xd9")
    jpeg3 = tag(35, struct.pack("<H", 8) + struct.pack("<I", 0) + b"\xff\xd8\xff\xd9")
    sound = tag(14, struct.pack("<H", 9) + b"\x00" * 16)
    stream = tag(18, b"\x00" * 8)
    button_sound = tag(23, struct.pack("<H", 5) + b"\x01" + struct.pack("<H", 9) + b"\x00" * 8 + end())
    return swf(
        lossless + jpeg2 + jpeg3 + sound + stream + button_sound
        + export("MediaSprite", 6) + tag(1) + end()
    )


def build_metadata() -> bytes:
    meta = tag(1 + 76, string("<rdf/>"))  # stagMetadata = 77
    product = tag(41, struct.pack("<iiHHI", 0, 0, 4, 16, 20171115) + b"\x00" * 8)
    bg = tag(9, b"\xff\x00\x00")
    frame_label = tag(43, string("start") + b"\x00")
    scale_grid = tag(78, struct.pack("<H", 1) + struct.pack("<IIII", 0, 0, 100, 100))
    return swf(product + meta + bg + frame_label + scale_grid + tag(1) + end())


def main() -> int:
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, data in {
        "actions.swf": build_actions(),
        "text.swf": build_text(),
        "media.swf": build_media(),
        "metadata.swf": build_metadata(),
    }.items():
        (out / name).write_bytes(data)
        print(name, len(data))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
