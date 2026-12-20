#!/usr/bin/env python3
"""Regenerate the synthetic binary/asset fixtures for the synth2 coverage script.

Writes small deterministic inputs under tests/coverage/cases/synth2/_assets/:
tag-diverse SWFs (shapes/bits/fonts/text/buttons/media/sprite modes), hand
crafted MP3 frames, image format variants (Pillow), rich/gzipped SVGs, a WAV,
a subset CFF OTF, and prebuilt SWC variants (catalog.xml shapes rewritten over
a library.swf compiled once with the reference compc).

The coverage runner consumes the committed fixtures and never runs this
script; it exists for reproducibility/audit. SWC building shells out to the
reference compc wrapper (no JaCoCo agent) exactly once per base library.

# /// script
# requires-python = ">=3.11"
# dependencies = ["Pillow"]
# ///
"""
from __future__ import annotations

import argparse
import gzip
import io
import os
import pathlib
import shutil
import struct
import subprocess
import wave
import zipfile
import zlib

ROOT = pathlib.Path(__file__).resolve().parent
ASSETS = ROOT / "cases/synth2/_assets"
FLEX_HOME = pathlib.Path(os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin")))

# ---------------------------------------------------------------- SWF helpers

def bits_write(values):
    """values: iterable of (value, width_bits). MSB-first packing."""
    out = bytearray()
    acc = 0
    used = 0
    for value, width in values:
        for i in reversed(range(width)):
            acc = (acc << 1) | ((value >> i) & 1)
            used += 1
            if used == 8:
                out.append(acc); acc = 0; used = 0
    if used:
        out.append(acc << (8 - used))
    return bytes(out)


def rect(xmin, xmax, ymin, ymax):
    n = max(xmin.bit_length(), xmax.bit_length(), ymin.bit_length(),
            ymax.bit_length(), 1)
    # signed values: account for sign bit via two's complement masking in writer
    vals = [(n, 5)]
    for v in (xmin, xmax, ymin, ymax):
        vals.append((v & ((1 << n) - 1), n))
    return bits_write(vals)


def tag(code, body=b""):
    n = len(body)
    header = (code << 6) | (0x3F if n >= 63 else n)
    out = struct.pack("<H", header)
    if n >= 63:
        out += struct.pack("<I", n)
    return out + body


def cstr(s):
    return s.encode() + b"\x00"


def swf(tags, version=10):
    body = rect(0, 400, 0, 400) + struct.pack("<H", 0x1800) + struct.pack("<H", 1) + tags
    return b"FWS" + bytes([version]) + struct.pack("<I", len(body) + 8) + body


MATRIX_IDENTITY = b"\x00"


def matrix_translate(x, y):
    n = max(abs(x).bit_length(), abs(y).bit_length(), 1)
    vals = [(0, 1), (0, 1), (n, 5), (x & ((1 << n) - 1), n), (y & ((1 << n) - 1), n)]
    return bits_write(vals)


def cxform(has_add=True, has_mult=True, nbits=8, mult=(128, 128, 128), add=(0, 0, 0)):
    vals = [(1 if has_add else 0, 1), (1 if has_mult else 0, 1), (nbits, 4)]
    if has_mult:
        for v in mult:
            vals.append((v & ((1 << nbits) - 1), nbits))
    if has_add:
        for v in add:
            vals.append((v & ((1 << nbits) - 1), nbits))
    return bits_write(vals)


def cxforma(has_add=True, has_mult=True, nbits=8):
    vals = [(1 if has_add else 0, 1), (1 if has_mult else 0, 1), (nbits, 4)]
    if has_mult:
        for v in (128, 128, 128, 128):
            vals.append((v, nbits))
    if has_add:
        for v in (0, 0, 0, 0):
            vals.append((v, nbits))
    return bits_write(vals)


def rgb(r, g, b):
    return bytes([r, g, b])


def rgba(r, g, b, a):
    return bytes([r, g, b, a])


# --- shape encoding -----------------------------------------------------------

def fillstyles(shape_code, styles):
    """styles: list of byte strings already encoded per style (type byte first)."""
    assert len(styles) < 255
    return bytes([len(styles)]) + b"".join(styles)


def solid_rgb(r, g, b):
    return b"\x00" + rgb(r, g, b)


def solid_rgba(r, g, b, a):
    return b"\x00" + rgba(r, g, b, a)


def gradient_fill(ftype, records, alpha, focal=False):
    """records: list of (ratio, colorbytes)."""
    hdr = bytes([(0 << 6) | (1 << 4) | len(records)])
    body = bytes([ftype]) + MATRIX_IDENTITY + hdr
    for ratio, col in records:
        body += bytes([ratio]) + col
    if focal:
        body += struct.pack("<H", 0x4000)  # FIXED8 0.25? (8.8 -> 0x4000 = 64.0) fine as bits
    return body


def bitmap_fill(ftype, bitmap_id):
    return bytes([ftype]) + struct.pack("<H", bitmap_id) + MATRIX_IDENTITY


def linestyles_rgb(styles):
    return bytes([len(styles)]) + b"".join(struct.pack("<H", w) + rgb(*c) for w, c in styles)


def linestyles_rgba(styles):
    return bytes([len(styles)]) + b"".join(struct.pack("<H", w) + rgba(*c) for w, c in styles)


def linestyles4(styles):
    """styles: (width, flags, miter_or_None, fillbytes) flags UI16 LE.
    hasFillStyle bit 0x0008, hasMiterJoint (flags & 0x30) == 0x20."""
    out = bytes([len(styles)])
    for width, flags, miter, fill in styles:
        out += struct.pack("<H", width) + struct.pack("<H", flags)
        if miter is not None:
            out += struct.pack("<H", miter)
        out += fill
    return out


def shape_records_bytes(ops, num_fill_bits, num_line_bits):
    """ops: list of tuples; bit-packed, byte aligned at the end.
    ('move', x, y), ('fill0', i), ('fill1', i), ('line', i),
    ('newstyles', fillbytes, linebytes) -> also resets num bits to (1,1) like
    the embedded arrays say; caller keeps first-record counts consistent.
    ('hline', dx, nbits), ('vline', dy, nbits), ('line', dx, dy, nbits),
    ('curve', cdx, cdy, adx, ady, nbits)
    Terminating end record is appended automatically.
    """
    vals = []

    def sb(v, n):
        return (v & ((1 << n) - 1), n)

    for op in ops:
        if op[0] == "newstyles":
            # type 0, newStyles 1, others 0; then byte-aligned arrays follow.
            vals += [(0, 1), (1, 1), (0, 1), (0, 1), (0, 1), (0, 1)]
            # flush bits to a byte boundary, then raw bytes, then counts byte.
            vals.append(("align", None))
            vals.append(("raw", op[1] + op[2] + bytes([(num_fill_bits << 4) | num_line_bits])))
            continue
        if op[0] == "curve":
            _, cdx, cdy, adx, ady, n = op
            vals += [(1, 1), (0, 1), (n - 2, 4), sb(cdx, n), sb(cdy, n), sb(adx, n), sb(ady, n)]
        elif op[0] == "hline":
            _, dx, n = op
            vals += [(1, 1), (1, 1), (n - 2, 4), (0, 1), (0, 1), sb(dx, n)]
        elif op[0] == "vline":
            _, dy, n = op
            vals += [(1, 1), (1, 1), (n - 2, 4), (0, 1), (1, 1), sb(dy, n)]
        elif op[0] == "gline":
            _, dx, dy, n = op
            vals += [(1, 1), (1, 1), (n - 2, 4), (1, 1), sb(dx, n), sb(dy, n)]
        elif op[0] in ("move", "fill0", "fill1", "line", "style"):
            is_move = "move" in op[1:]
            # generic style change built from kwargs dict in op[1]
            d, = [op[1]] if op[0] == "style" else [None]
            if op[0] == "move":
                d = {"move": (op[1], op[2])}
            elif op[0] == "fill0":
                d = {"fill0": op[1]}
            elif op[0] == "fill1":
                d = {"fill1": op[1]}
            elif op[0] == "line":
                d = {"line": op[1]}
            vals += [(0, 1),
                     (1 if d.get("newstyles") else 0, 1),
                     (1 if "line" in d else 0, 1),
                     (1 if "fill1" in d else 0, 1),
                     (1 if "fill0" in d else 0, 1),
                     (1 if "move" in d else 0, 1)]
            if "move" in d:
                mx, my = d["move"]
                n = max(abs(mx).bit_length(), abs(my).bit_length(), 1)
                vals += [(n, 5), sb(mx, n), sb(my, n)]
            if "fill0" in d:
                vals.append((d["fill0"], num_fill_bits))
            if "fill1" in d:
                vals.append((d["fill1"], num_fill_bits))
            if "line" in d:
                vals.append((d["line"], num_line_bits))
    # end record: type 0 + all state bits 0
    vals += [(0, 1)] * 6

    out = bytearray()
    acc_bits = []
    cur = 0
    used = 0
    pending_sync = False

    def flush_byte(pad=True):
        nonlocal cur, used
        if used:
            out.append(cur << (8 - used) if pad else cur)
            cur = 0; used = 0

    for v, w in vals:
        if v == "align":
            flush_byte(True)
            continue
        if v == "raw":
            out += w
            continue
        for i in reversed(range(w)):
            cur = (cur << 1) | ((v >> i) & 1)
            used += 1
            if used == 8:
                out.append(cur); cur = 0; used = 0
    flush_byte(True)
    return bytes(out)


def shape_with_style(shape_code, fills, lines, ops, num_fill_bits=4, num_line_bits=4):
    return fills + lines + bytes([(num_fill_bits << 4) | num_line_bits]) + \
        shape_records_bytes(ops, num_fill_bits, num_line_bits)


def simple_shape_ops():
    return [
        ("style", {"move": (0, 0), "fill0": 1}),
        ("hline", 200, 8),
        ("vline", 200, 8),
        ("gline", -200, -200, 9),
        ("curve", 10, 10, 20, 0, 6),
    ]


def define_shape(code, cid, fills, lines, ops, nfb=4, nlb=4):
    return tag(code, struct.pack("<H", cid) + rect(0, 400, 0, 400) +
               shape_with_style(code, fills, lines, ops, nfb, nlb))


def define_shape4(cid, fills, lines, ops, winding=True, non_scaling=False, scaling=True):
    flags = 0
    if winding:
        flags |= 0x04  # readUBits(5) then bit: usesFillWindingRule is bit2 of the byte
    if non_scaling:
        flags |= 0x02
    if scaling:
        flags |= 0x01
    return tag(83, struct.pack("<H", cid) + rect(0, 400, 0, 400) + rect(0, 400, 0, 400) +
               bytes([flags]) + shape_with_style(83, fills, lines, ops))


def morph_solid(c1, c2):
    return b"\x00" + rgba(*c1) + rgba(*c2)


def morph_gradient(ftype, focal=False):
    # MorphGradRecord: startRatio UI8, startColor RGBA, endRatio UI8, endColor RGBA
    recs = bytes([0]) + rgba(255, 0, 0, 255) + bytes([255]) + rgba(0, 0, 255, 255) + \
        bytes([128]) + rgba(0, 255, 0, 128) + bytes([255]) + rgba(0, 0, 255, 0)
    body = bytes([ftype]) + MATRIX_IDENTITY + MATRIX_IDENTITY + bytes([2]) + recs
    if focal:
        body += struct.pack("<hh", 0, 128)  # ratio1, ratio2 (MorphShape2 only)
    return body


def morph_bitmap(ftype, bitmap_id):
    return bytes([ftype]) + struct.pack("<H", bitmap_id) + MATRIX_IDENTITY + MATRIX_IDENTITY


def morph_fillstyles(styles):
    return bytes([len(styles)]) + b"".join(styles)


def morph_fillstyles255(styles):
    return count255_header(styles)


def morph_linestyles_v1_255(styles):
    return count255_header([struct.pack("<HH", sw, ew) + rgba(*c1) + rgba(*c2) for sw, ew, c1, c2 in styles])


def morph_linestyles_v1(styles):
    """(startW, endW, startColorRGBA, endColorRGBA)"""
    out = bytes([len(styles)])
    for sw, ew, c1, c2 in styles:
        out += struct.pack("<HH", sw, ew) + rgba(*c1) + rgba(*c2)
    return out


def morph_linestyles_v2(styles):
    """(startW, endW, flagsbyte_bits, miter_or_None, fill_or_None, colors_or_None)
    flags byte per decoder: startCaps UB2, joint UB2, hasFill bit, noHScale,
    noVScale, pixelHinting, reserved UB5, noClose bit, endCaps UB2."""
    out = bytes([len(styles)])
    for sw, ew, fl, miter, fill, colors in styles:
        out += struct.pack("<HH", sw, ew)
        bits = bits_write(fl)
        out += bits
        if miter is not None:
            out += struct.pack("<H", miter)
        if colors is not None:
            out += rgba(*colors[0]) + rgba(*colors[1])
        if fill is not None:
            out += fill
    return out


def morph_shape(code, cid, fills, lines, with_end=True):
    start_edges = bytes([0x44]) + shape_records_bytes(simple_shape_ops(), 4, 4)
    body = struct.pack("<H", cid) + rect(0, 400, 0, 400) + rect(0, 400, 0, 400)
    if code == 84:  # MorphShape2: edge bounds + flags byte
        body += rect(0, 400, 0, 400) + rect(0, 400, 0, 400) + b"\x00"
    offset = 0xFFFF if with_end else 0
    body += struct.pack("<I", offset) + fills + lines + start_edges
    if with_end:
        body += start_edges
    return tag(code, body)


def export_assets(pairs):
    body = struct.pack("<H", len(pairs))
    for cid, name in pairs:
        body += struct.pack("<H", cid) + cstr(name)
    return tag(56, body)


def sprite_tag(cid, framecount, inner, pad=b""):
    return tag(39, struct.pack("<HH", cid, framecount) + inner + tag(0) + pad)


def count255_header(items):
    return b"\xff" + struct.pack("<H", len(items)) + b"".join(items)


def fillstyles255(styles):
    return count255_header(styles)


def linestyles_rgb255(styles):
    return count255_header([struct.pack("<H", w) + rgb(*c) for w, c in styles])


def place_object2(depth, char_id=None, matrix=None, cx=None, ratio=None,
                  name=None, clip_depth=None, flags2=0, blend=None, filters=None,
                  classname=None, clip_actions=None, cache_as_bitmap=False):
    flags = 0
    body = b""
    # order in decoder: flags, [flags2 (v3)], depth, [classname (v3)], charId,
    # matrix, cxform, ratio, name, clipDepth, [filters, blend (v3)], clipActions
    if clip_actions is not None:
        flags |= 0x80
    if clip_depth is not None:
        flags |= 0x40
    if name is not None:
        flags |= 0x20
    if ratio is not None:
        flags |= 0x10
    if cx is not None:
        flags |= 0x08
    if matrix is not None:
        flags |= 0x04
    if char_id is not None:
        flags |= 0x02
    if classname is not None:
        flags2 |= 0x08
    if cache_as_bitmap:
        flags2 |= 0x04
    if filters is not None:
        flags2 |= 0x01
    if blend is not None:
        flags2 |= 0x02
    v3 = bool(flags2) or blend is not None or filters is not None or classname is not None or cache_as_bitmap
    body += bytes([flags, flags2]) if v3 else bytes([flags])
    body += struct.pack("<H", depth)
    if classname is not None:
        body += cstr(classname)
    if char_id is not None:
        body += struct.pack("<H", char_id)
    if matrix is not None:
        body += matrix
    if cx is not None:
        body += cx
    if ratio is not None:
        body += struct.pack("<H", ratio)
    if name is not None:
        body += cstr(name)
    if clip_depth is not None:
        body += struct.pack("<H", clip_depth)
    if filters is not None:
        body += bytes([len(filters)]) + b"".join(filters)
    if blend is not None:
        body += bytes([blend])
    if clip_actions is not None:
        body += clip_actions
    return body


def place2(depth, **kw):
    return tag(26, place_object2(depth, **kw))


def place3(depth, **kw):
    kw.setdefault("flags2", 0)
    # force v3 two-byte flags header by pre-setting blend/filter/classname or cache bit
    if kw.get("filters") is None and kw.get("blend") is None and kw.get("classname") is None:
        kw["blend"] = 0  # blendMode 0 (normal) still emits the byte
    return tag(70, place_object2(depth, **kw))


def clip_actions_blob(actions):
    return struct.pack("<HI", 0, 0x0001) + struct.pack("<I", 0x0001) + \
        struct.pack("<I", len(actions)) + actions + struct.pack("<I", 0)


# --- filters (PlaceObject3 / button records) ----------------------------------

# NOTE: filter IDs below follow flash.swf.types.*Filter.ID in this SDK
# (0-based: DropShadow 0, Blur 1, Glow 2, Bevel 3, GradientGlow 4,
# Convolution 5, ColorMatrix 6, GradientBevel 7), which is what
# TagDecoder.decodeFilterList switches on.
def f_dropshadow():
    return b"\x00" + rgba(0, 0, 0, 128) + struct.pack("<iiiiH", 0x80000, 0x80000, 0x400000, 0x20000, 128) + b"\x3f"


def f_blur():
    return b"\x01" + struct.pack("<ii", 0x40000, 0x40000) + b"\x02"


def f_glow():
    return b"\x02" + rgba(255, 255, 0, 255) + struct.pack("<iiH", 0x40000, 0x40000, 128) + b"\x07"


def f_bevel():
    return b"\x03" + rgba(255, 255, 255, 255) + rgba(0, 0, 0, 255) + \
        struct.pack("<iiiiH", 0x40000, 0x40000, 0x400000, 0x20000, 128) + b"\x1f"


def f_gradglow():
    body = b"\x04" + bytes([2]) + rgba(255, 0, 0, 255) + rgba(0, 0, 255, 128) + bytes([0, 255])
    return body + struct.pack("<iiH", 0x40000, 0x40000, 128) + b"\xff"


def f_convolution():
    vals = [1.0] + [0.0] * 8
    return b"\x05" + bytes([3, 3]) + struct.pack("<ff", 1.0, 0.0) + \
        b"".join(struct.pack("<f", v) for v in vals) + rgba(0, 0, 0, 255) + b"\x01"


def f_colormatrix():
    return b"\x06" + b"".join(struct.pack("<f", 1.0 if i % 5 == 0 else 0.0) for i in range(20))


def f_gradbevel():
    body = b"\x07" + bytes([2]) + rgba(255, 0, 0, 255) + rgba(0, 0, 255, 128) + bytes([0, 255])
    return body + struct.pack("<iiH", 0x40000, 0x40000, 128) + b"\xff"


def all_filters():
    return [f_dropshadow(), f_blur(), f_glow(), f_bevel(), f_gradglow(), f_convolution(),
            f_colormatrix(), f_gradbevel()]


# --- fonts / text -------------------------------------------------------------

def empty_glyph():
    return b"\x00\x00"  # numFillBits=0, numLineBits=0, end record


def define_font1(cid, nglyphs=2):
    body = struct.pack("<H", cid) + struct.pack("<H", 2 * nglyphs)
    for i in range(1, nglyphs):
        body += struct.pack("<H", 2 * i)
    body += empty_glyph() * nglyphs
    return tag(10, body)


def define_font2or3(code, cid, name, nglyphs=2, wide_offsets=False, wide_codes=False,
                    layout=False, italic=False, bold=False, kerning=False):
    flags = bits_write([(1 if layout else 0, 1), (0, 3), (1 if wide_offsets else 0, 1),
                        (1 if wide_codes else 0, 1), (1 if italic else 0, 1),
                        (1 if bold else 0, 1)])
    body = struct.pack("<H", cid) + flags + bytes([1])  # langCode
    nb = name.encode()
    # SwfDecoder.readLengthString (SWF>=6) drops the last byte: the length
    # prefix counts the trailing NUL terminator.
    body += bytes([len(nb) + 1]) + nb + b"\x00"
    body += struct.pack("<H", nglyphs)
    offsets = [2 * i for i in range(nglyphs)]
    for o in offsets:
        body += struct.pack("<I" if wide_offsets else "<H", o)
    if nglyphs:
        body += struct.pack("<I" if wide_offsets else "<H", 2 * nglyphs)
    body += empty_glyph() * nglyphs
    for i in range(nglyphs):
        body += struct.pack("<H" if wide_codes else "<B", 65 + i)
    if layout:
        body += struct.pack("<hhh", 800, -200, 100)
        for _ in range(nglyphs):
            body += struct.pack("<h", 500)
        for _ in range(nglyphs):
            body += rect(0, 500, -200, 800)
        if kerning:
            body += struct.pack("<H", 1)
            if wide_codes:
                body += struct.pack("<HHh", 65, 66, 20)
            else:
                body += struct.pack("<BBh", 65, 66, 20)
        else:
            body += struct.pack("<H", 0)
    return tag(code, body)


def define_font4(cid, name, data=None, italic=False, bold=False):
    flagbyte = bits_write([(0, 5), (1 if data is not None else 0, 1),
                           (1 if italic else 0, 1), (1 if bold else 0, 1)])
    body = struct.pack("<H", cid) + flagbyte + cstr(name)
    if data is not None:
        body += data
    return tag(91, body)


def text_record(flags, font_id=None, color=None, x=None, y=None, height=None,
                entries=(), glyph_bits=4, advance_bits=8):
    body = bytes([flags])
    if font_id is not None:
        body += struct.pack("<H", font_id)
    if color is not None:
        body += color
    if x is not None:
        body += struct.pack("<h", x)
    if y is not None:
        body += struct.pack("<h", y)
    if height is not None:
        body += struct.pack("<H", height)
    body += bytes([len(entries)])
    vals = []
    for idx, adv in entries:
        vals += [(idx, glyph_bits), (adv & ((1 << advance_bits) - 1), advance_bits)]
    body += bits_write(vals)
    return body


def define_text(code, cid, records, glyph_bits=4, advance_bits=8):
    body = struct.pack("<H", cid) + rect(0, 400, 0, 400) + MATRIX_IDENTITY
    body += bytes([glyph_bits, advance_bits])
    for r in records:
        body += r
    body += b"\x00"
    return tag(code, body)


def define_edit_text(cid, font_id=None, font_class=None, color=None, maxlength=None,
                     layout=False, varname="", text=None, all_flags=True):
    # flags order: hasText, wordWrap, multiline, password, readOnly, hasTextColor,
    # hasMaxLength, hasFont, hasFontClass, autoSize, hasLayout, noSelect, border,
    # wasStatic, html, useOutlines
    vals = [(1 if text is not None else 0, 1), (0, 1), (1, 1), (0, 1), (0, 1),
            (1 if color is not None else 0, 1),
            (1 if maxlength is not None else 0, 1),
            (1 if font_id is not None else 0, 1),
            (1 if font_class is not None else 0, 1),
            (0, 1), (1 if layout else 0, 1), (0, 1), (1, 1), (0, 1), (1, 1), (0, 1)]
    body = struct.pack("<H", cid) + rect(0, 400, 0, 400) + bits_write(vals)
    if font_id is not None:
        body += struct.pack("<HH", font_id, 240)
    if font_class is not None:
        body += cstr(font_class) + struct.pack("<H", 240)
    if color is not None:
        body += color
    if maxlength is not None:
        body += struct.pack("<H", maxlength)
    if layout:
        body += bytes([1]) + struct.pack("<HHHh", 10, 20, 0, 40)
    body += cstr(varname)
    if text is not None:
        body += cstr(text)
    return tag(37, body)


# --- sound info / buttons ------------------------------------------------------

def sound_info(envelope=False, loops=None, in_point=None, out_point=None,
               sync_stop=False, sync_no_multiple=False):
    vals = [(0, 2), (1 if sync_stop else 0, 1), (1 if sync_no_multiple else 0, 1),
            (1 if envelope else 0, 1), (1 if loops is not None else 0, 1),
            (1 if out_point is not None else 0, 1), (1 if in_point is not None else 0, 1)]
    body = bits_write(vals)
    if in_point is not None:
        body += struct.pack("<I", in_point)
    if out_point is not None:
        body += struct.pack("<I", out_point)
    if loops is not None:
        body += struct.pack("<H", loops)
    if envelope:
        # points: UI8 count, then per point UI32 pos + SI16 left + SI16 right
        # (decoder reads a UI64 per record).
        body += bytes([2]) + struct.pack("<Ihh", 0, 4096, 4096) + struct.pack("<Ihh", 1024, 2048, 2048)
    return body


def button_record(char_id, depth, states, matrix=MATRIX_IDENTITY, with_cxforma=True):
    # states: subset of hit/down/over/up; tag7: reserved4 hit down over up, no cxforma.
    # tag34 (v2): reserved2 blend filter hit down over up, then cxforma.
    b = 0
    if "hit" in states: b |= 0x08
    if "down" in states: b |= 0x04
    if "over" in states: b |= 0x02
    if "up" in states: b |= 0x01
    out = bytes([b]) + struct.pack("<HH", char_id, depth) + matrix
    if with_cxforma:
        out += cxforma()
    return out


def button_record_v2(char_id, depth, states, blend=None, filters=None):
    b = 0
    if blend is not None: b |= 0x20
    if filters is not None: b |= 0x10
    if "hit" in states: b |= 0x08
    if "down" in states: b |= 0x04
    if "over" in states: b |= 0x02
    if "up" in states: b |= 0x01
    body = bytes([b]) + struct.pack("<HH", char_id, depth) + MATRIX_IDENTITY + cxforma()
    if filters is not None:
        body += bytes([len(filters)]) + b"".join(filters)
    if blend is not None:
        body += bytes([blend])
    return body


def define_button2(cid, records, cond_actions):
    """cond_actions: list of (condbyte, actionbytes) where actionbytes ends 0x00.
    Follows the offset pattern TagDecoder.decodeDefineButton2 expects (verified
    against actions3-style bodies): actionOffset field = 1, one pad byte, then
    per record UI16 nextOffset(2+2+len) unless last, then UI16(0) terminator
    is consumed as the final record's leading offset by the decoder loop."""
    body = struct.pack("<H", cid) + b"\x00" + struct.pack("<H", 1 if cond_actions else 0)
    for r in records:
        body += r
    body += b"\x00"  # record terminator
    if cond_actions:
        for i, (cond, acts) in enumerate(cond_actions):
            if i < len(cond_actions) - 1:
                body += struct.pack("<H", 4 + len(acts)) + bytes([cond, 0]) + acts
            else:
                body += struct.pack("<H", 0) + bytes([cond, 0]) + acts
    return tag(34, body)


def simple_actions():
    return b"\x04\x00"  # Play + End (act(0x04) then terminator 0x00 via second? keep raw below)


def stop_actions():
    return b"\x07\x00"  # Stop(0x07) End(0x00)


# --- SWF tag zoo assemblers -----------------------------------------------------

JPEG_BYTES_CACHE = None


def tiny_jpeg():
    global JPEG_BYTES_CACHE
    if JPEG_BYTES_CACHE is None:
        from PIL import Image
        buf = io.BytesIO()
        Image.new("RGB", (4, 4), (200, 30, 40)).save(buf, format="JPEG")
        JPEG_BYTES_CACHE = buf.getvalue()
    return JPEG_BYTES_CACHE


def build_shapes_swf():
    ops = simple_shape_ops()
    jpg = tiny_jpeg()
    tags = b""
    tags += tag(8, jpg)  # JPEGTables
    tags += tag(21, struct.pack("<H", 10) + jpg)  # DefineBitsJPEG2 id10 (bitmap fill ref)
    # DefineShape (2): RGB fills/lines
    tags += define_shape(2, 11, fillstyles(2, [solid_rgb(255, 0, 0)]),
                         linestyles_rgb([(20, (0, 0, 0))]), ops)
    # DefineShape2 (22): solid + linear + radial + bitmap fills, newstyles mid-shape
    newfills = fillstyles(22, [solid_rgb(0, 255, 0)])
    newlines = linestyles_rgb([(40, (0, 0, 255))])
    ops2 = [("style", {"move": (0, 0), "fill0": 1}),
            ("hline", 100, 8),
            ("newstyles", newfills, newlines),
            ("style", {"fill0": 1, "line": 1}),
            ("vline", 100, 8),
            ("curve", 5, 5, 10, 0, 6)]
    fills2 = fillstyles(22, [
        solid_rgb(255, 0, 0),
        gradient_fill(0x10, [(0, rgb(255, 0, 0)), (255, rgb(0, 0, 255))], alpha=False),
        gradient_fill(0x12, [(0, rgb(0, 255, 0)), (128, rgb(255, 255, 0))], alpha=False),
        bitmap_fill(0x40, 10),
        bitmap_fill(0x43, 10),
    ])
    tags += define_shape(22, 12, fills2, linestyles_rgb([(20, (0, 0, 0)), (10, (255, 255, 255))]), ops2, nfb=3, nlb=2)
    # DefineShape3 (32): RGBA + focal gradient
    fills3 = fillstyles(32, [
        solid_rgba(255, 0, 0, 128),
        gradient_fill(0x13, [(0, rgba(255, 0, 0, 255)), (255, rgba(0, 0, 255, 128))], alpha=True, focal=True),
    ])
    tags += define_shape(32, 13, fills3, linestyles_rgba([(30, (0, 0, 0, 255))]), ops)
    # DefineShape4 (83): line with fill style + miter joint (flags 0x0028: hasFill 0x08 | miter 0x20)
    fills4 = fillstyles(83, [solid_rgba(0, 255, 0, 255)])
    lines4 = linestyles4([(25, 0x0028, 0x200, solid_rgba(0, 0, 255, 200)),
                          (15, 0x0000, None, rgba(255, 0, 0, 255))])
    tags += define_shape4(14, fills4, lines4, ops)
    # DefineMorphShape (46)
    mfills = morph_fillstyles([
        morph_solid((255, 0, 0, 255), (0, 0, 255, 255)),
        morph_gradient(0x10),
        morph_bitmap(0x41, 10),
    ])
    tags += morph_shape(46, 15, mfills, morph_linestyles_v1([(20, 40, (255, 0, 0, 255), (0, 0, 255, 128))]))
    # DefineMorphShape2 (84): focal morph gradient + hasFill miter morph line
    mfills2 = morph_fillstyles([
        morph_gradient(0x13, focal=True),
        morph_solid((0, 255, 0, 255), (255, 255, 0, 255)),
    ])
    # flags bits: startCaps(2)=1, joint(2)=2(miter), hasFill=1, noH=0,noV=0,pix=0,reserved5=0,noClose=0,endCaps(2)=2
    fl = [(1, 2), (2, 2), (1, 1), (0, 1), (0, 1), (0, 1), (0, 5), (0, 1), (2, 2)]
    mlines2 = morph_linestyles_v2([
        (20, 40, fl, 0x200, morph_solid((255, 0, 0, 255), (0, 255, 0, 255)), None),
        (10, 10, [(0, 2), (0, 2), (0, 1), (0, 1), (0, 1), (0, 1), (0, 5), (1, 1), (0, 2)], None, None,
         ((255, 0, 0, 255), (0, 0, 255, 255))),
    ])
    tags += morph_shape(84, 16, mfills2, mlines2)
    # 255-count fill/line style arrays (UI16 count escape) + bitmap fill to a
    # nonexistent character (decoder error branch, bitmap left null)
    fills255 = fillstyles255([solid_rgb(10, 20, 30)] * 255)
    lines255 = linestyles_rgb255([(20, (0, 0, 0))] * 255)
    tags += define_shape(22, 17, fills255, lines255,
                         [("style", {"move": (0, 0), "fill0": 1, "line": 1}), ("hline", 100, 8)])
    tags += define_shape(22, 18, fillstyles(22, [bitmap_fill(0x40, 999), solid_rgb(1, 2, 3)]),
                         linestyles_rgb([(20, (0, 0, 0))]), ops)
    # morph variants: 255 fills, 255 lines, bitmap fill to nonexistent id
    tags += morph_shape(46, 19, morph_fillstyles255([morph_solid((255, 0, 0, 255), (0, 0, 255, 255))] * 255),
                        morph_linestyles_v1([(20, 20, (0, 0, 0, 255), (255, 255, 255, 255))]))
    tags += morph_shape(46, 20, mfills, morph_linestyles_v1_255([(20, 20, (0, 0, 0, 255), (255, 255, 255, 255))] * 255))
    tags += morph_shape(46, 21, morph_fillstyles([morph_bitmap(0x41, 999)]),
                        morph_linestyles_v1([(20, 20, (0, 0, 0, 255), (255, 255, 255, 255))]))
    # exported sprite referencing shape 12 (zero pad bytes after its End tag
    # exercise decodeDefineSprite's trailing-data loop)
    inner = place2(1, char_id=12, matrix=MATRIX_IDENTITY) + tag(1)
    tags += sprite_tag(1, 1, inner, pad=b"\x00\x00")
    tags += export_assets([(1, "ZooSprite")])
    tags += tag(1) + tag(0)
    return swf(tags)


def lossless_body(fmt, w, h, kind):
    """kind: 'rgb' (tag20 fmt3 table) or 'rgba' (tag36 fmt3); fmt 4/5 raw."""
    if fmt == 3:
        ncolors = 2
        padded_w = ((w + 3) // 4) * 4
        row = bytes([i % ncolors for i in range(w)] + [0] * (padded_w - w))
        if kind == "rgb":
            table = rgb(255, 0, 0) + rgb(0, 0, 255)
        else:
            table = rgba(255, 0, 0, 255) + rgba(0, 0, 255, 128)
        raw = table + row * h
        return bytes([fmt]) + struct.pack("<HH", w, h) + bytes([ncolors - 1]) + zlib.compress(raw)
    raw = bytes((i * 37) & 0xFF for i in range(w * h * 4))
    return bytes([fmt]) + struct.pack("<HH", w, h) + zlib.compress(raw)


def build_bits_swf():
    jpg = tiny_jpeg()
    tags = tag(8, jpg)
    tags += tag(6, struct.pack("<H", 10) + jpg)  # DefineBits
    tags += tag(21, struct.pack("<H", 11) + jpg)  # DefineBitsJPEG2
    alpha = zlib.compress(bytes([255] * 16))
    tags += tag(35, struct.pack("<HI", 12, len(jpg)) + jpg + alpha)  # DefineBitsJPEG3
    cid = 13
    for fmt in (3, 4, 5):
        # fmt3 with width 5 exercises decodeColorMapData row padding to mult of 4
        tags += tag(20, struct.pack("<H", cid) + lossless_body(fmt, 5 if fmt == 3 else 4, 2, "rgb")); cid += 1
    for fmt in (3, 4, 5):
        tags += tag(36, struct.pack("<H", cid) + lossless_body(fmt, 4, 2, "rgba")); cid += 1
    inner = place2(1, char_id=13, matrix=MATRIX_IDENTITY) + tag(1)
    tags += sprite_tag(1, 1, inner)
    tags += export_assets([(1, "ZooSprite"), (12, "Jpeg3Sym"), (16, "LosslessSym")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_fonts_swf(otf_bytes):
    tags = b""
    tags += define_font1(10, 2)
    # DefineFontInfo (13) for font 10, narrow codes
    flags = bits_write([(0, 3), (0, 1), (1, 1), (0, 1), (0, 1), (0, 1)])  # reserved3 shiftJIS ansi italic bold wideCodes
    tags += tag(13, struct.pack("<H", 10) + bytes([9]) + b"ZooFont1\x00" + flags + bytes([65, 66]))
    tags += define_font2or3(48, 11, "ZooFont2", nglyphs=2, wide_offsets=False, wide_codes=False, layout=False)
    tags += define_font2or3(75, 12, "ZooFont3", nglyphs=2, wide_offsets=True, wide_codes=True,
                            layout=True, italic=True, bold=True, kerning=True)
    # DefineFontName (88) for font 12
    tags += tag(88, struct.pack("<H", 12) + cstr("Zoo Font 3") + cstr("Copyright Zoo"))
    # DefineFontAlignZones (73) for font 12 (2 glyphs)
    zones = struct.pack("<H", 12) + bytes([0x40])  # csmHint UB2=1, reserved UB6=0 -> bits 01 000000 = 0x40
    zones += bytes([1]) + struct.pack("<I", 0x00010002) + bytes([0x0F])
    zones += bytes([0, 0x0F])
    tags += tag(73, zones)
    # DefineFontInfo2 (62) for font 10, wideCodes must be 1
    flags2 = bits_write([(0, 3), (0, 1), (0, 1), (0, 1), (1, 1), (1, 1)])
    tags += tag(62, struct.pack("<H", 10) + bytes([9]) + b"ZooFont1\x00" + flags2 + bytes([1]) + struct.pack("<HH", 65, 66))
    # DefineFont4 variants
    tags += define_font4(14, "ZooFont4CFF", data=otf_bytes[:64])
    tags += define_font4(15, "ZooFont4Empty", data=None, bold=True)
    # DefineText (11) id20 font11: flags 0x0F triggers font+color+x+y+height in this decoder
    rec1 = text_record(0x0F, font_id=11, color=rgb(255, 0, 0), x=10, y=20, height=240,
                       entries=[(0, 500), (1, 600)])
    tags += define_text(11, 20, [rec1])
    # DefineText2 (33) id21 font12 + color-only record
    rec2 = text_record(0x0F, font_id=12, color=rgba(0, 0, 255, 128), x=0, y=0, height=200,
                       entries=[(1, 700)])
    rec3 = text_record(0x04, color=rgba(0, 255, 0, 255), entries=[(0, 100)])
    tags += define_text(33, 21, [rec2, rec3])
    # DefineEditText id22 full-featured (font 11), id23 fontClass only
    tags += define_edit_text(22, font_id=11, color=rgba(0, 0, 0, 255), maxlength=42,
                             layout=True, varname="zooVar", text="Hello Zoo")
    tags += define_edit_text(23, font_class="zoo.ZooFontClass", varname="zooVar2", text=None)
    # CSMTextSettings (74) referencing text 20
    csm_flags = bits_write([(1, 2), (2, 3), (0, 3)])
    tags += tag(74, struct.pack("<H", 20) + csm_flags + struct.pack("<I", 0x3F800000) +
                struct.pack("<I", 0x40000000) + b"\x00")
    # duplicate FontInfo for font 10 (redefined error branch)
    tags += tag(13, struct.pack("<H", 10) + bytes([9]) + b"ZooFont1\x00" + flags + bytes([65, 66]))
    inner = place2(1, char_id=21, matrix=MATRIX_IDENTITY) + tag(1)
    tags += sprite_tag(1, 1, inner)
    # CSMTextSettings targeting the sprite (non-text error branch)
    tags += tag(74, struct.pack("<H", 1) + csm_flags + struct.pack("<I", 0x3F800000) +
                struct.pack("<I", 0x40000000) + b"\x00")
    tags += export_assets([(1, "ZooSprite"), (21, "ZooText"), (20, "ZooText1")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_buttons_swf():
    ops = simple_shape_ops()
    tags = define_shape(22, 12, fillstyles(22, [solid_rgb(255, 0, 0)]), linestyles_rgb([(20, (0, 0, 0))]), ops)
    # DefineSound id10: format2(MP3) rate3(44k) size1 type0, sampleCount, data
    snd_flags = bits_write([(2, 4), (3, 2), (1, 1), (0, 1)])
    tags += tag(14, struct.pack("<H", 10) + snd_flags + struct.pack("<I", 1152) + b"\xff\xfb\x90\x00" + b"\x00" * 32)
    # Button2 id11: plain up record + blend/filter over record
    acts1 = stop_actions()
    acts2 = b"\x26\x01\x00"  # Trace-ish? use push-free: 0x26 needs stack; decoder only decodes actions list structurally
    acts2 = stop_actions()
    recs = [button_record_v2(12, 1, {"up"}),
            button_record_v2(12, 2, {"over", "down"}, blend=5, filters=[f_blur(), f_glow()])]
    tags += define_button2(11, recs, [(0x00, acts1), (0x02, acts2)])
    # DefineButtonCxform (23) for button 11 (TagValues: 17=ButtonSound, 23=ButtonCxform)
    tags += tag(23, struct.pack("<H", 11) + cxform())
    # DefineButtonSound (17): sound0 = id10 with full soundinfo, rest 0
    tags += tag(17, struct.pack("<HH", 11, 10) + sound_info(envelope=True, loops=3, in_point=100, out_point=900) +
                struct.pack("<HHH", 0, 0, 0))
    # duplicate ButtonCxform (redefined error branch)
    tags += tag(23, struct.pack("<H", 11) + cxform())
    # second ButtonSound (redefined) with sound1/2/3 all set
    tags += tag(17, struct.pack("<HHH", 11, 0, 10) + sound_info() +
                struct.pack("<H", 10) + sound_info(sync_stop=True) +
                struct.pack("<H", 10) + sound_info())
    # DefineScalingGrid targeting the button (decoder Button branch)
    tags += tag(78, struct.pack("<H", 11) + rect(20, 200, 20, 200))
    # SoundStreamHead (18) non-MP3; SoundStreamHead2 (45) MP3
    head1 = bits_write([(0, 4), (3, 2), (1, 1), (0, 1), (0, 4), (3, 2), (1, 1), (1, 1)]) + struct.pack("<H", 1024)
    tags += tag(18, head1)
    head2 = bits_write([(0, 4), (3, 2), (1, 1), (1, 1), (2, 4), (3, 2), (1, 1), (0, 1)]) + struct.pack("<Hh", 2048, 576)
    tags += tag(45, head2)
    tags += tag(19, b"\x00" * 24)  # SoundStreamBlock
    # StartSound (15)
    tags += tag(15, struct.pack("<H", 10) + sound_info(sync_stop=True, in_point=7))
    # DefineVideoStream (60) id13 + VideoFrame (61)
    vflags = bits_write([(0, 4), (2, 3), (1, 1)])
    tags += tag(60, struct.pack("<HHHH", 13, 12, 320, 240) + vflags + bytes([7]))
    tags += tag(61, struct.pack("<HH", 13, 1) + b"\x00\x00\x01\x67" + b"\x11" * 16)
    inner = place2(1, char_id=12, matrix=MATRIX_IDENTITY) + tag(15, struct.pack("<H", 10) + sound_info()) + tag(1)
    tags += sprite_tag(1, 1, inner)
    tags += export_assets([(1, "ZooSprite"), (11, "ZooButton"), (10, "ZooSound")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_sprite_modes_swf():
    ops = simple_shape_ops()
    tags = b""
    tags += define_shape(22, 10, fillstyles(22, [solid_rgb(0, 200, 0)]), linestyles_rgb([(20, (0, 0, 0))]), ops)
    inner = b""
    inner += place2(1, char_id=10, matrix=matrix_translate(20, 20), ratio=128, name="inst1", clip_depth=9,
                    clip_actions=clip_actions_blob(stop_actions()))
    inner += place3(2, char_id=10, matrix=MATRIX_IDENTITY, cx=cxforma(), filters=all_filters(),
                    blend=10, cache_as_bitmap=True, classname="zoo.ZooCls")
    # PlaceObject (1): char, depth, matrix, trailing cxform RGB
    inner += tag(4, struct.pack("<HH", 10, 3) + MATRIX_IDENTITY + cxform())
    inner += tag(5, struct.pack("<HH", 10, 3))   # RemoveObject
    inner += tag(28, struct.pack("<H", 2))        # RemoveObject2
    inner += tag(12, stop_actions())              # DoAction (purged on embed)
    inner += tag(43, cstr("frame2") + b"\x01")    # FrameLabel with anchor
    inner += tag(66, struct.pack("<Hh", 1, 5))    # SetTabIndex
    inner += tag(1)
    tags += sprite_tag(1, 3, inner)
    # DoInitAction for sprite 1 (purged on embed)
    tags += tag(59, struct.pack("<H", 1) + stop_actions())
    # DefineScalingGrid targeting sprite 1 (already-defined on scaleGrid embed)
    tags += tag(78, struct.pack("<H", 1) + rect(20, 200, 20, 200))
    # ImportAssets (57) + ImportAssets2 (71)
    tags += tag(57, cstr("http://example.invalid/lib.swf") + struct.pack("<H", 1) + struct.pack("<H", 50) + cstr("ImpSym"))
    tags += tag(71, cstr("http://example.invalid/lib2.swf") + bytes([1, 1]) + b"\xAB" * 20 +
                struct.pack("<H", 1) + struct.pack("<H", 51) + cstr("ImpSym2"))
    # SymbolClass (76): shape 10 + top-level (id 0)
    tags += tag(76, struct.pack("<H", 2) + struct.pack("<H", 10) + cstr("ZooShape") +
                struct.pack("<H", 0) + cstr("zoo.Main"))
    # misc header-ish tags
    tags += tag(69, struct.pack("<I", 0x0F))                    # FileAttributes
    tags += tag(65, struct.pack("<HH", 256, 15))               # ScriptLimits (maxDepth, timeout: decoder reads 2x UI16? see decodeScriptLimits)
    tags += tag(58, cstr("secret"))                             # EnableDebugger
    tags += tag(64, struct.pack("<H", 0) + cstr("secret2"))    # EnableDebugger2
    tags += tag(93, struct.pack("<H", 0))                      # EnableTelemetry (decoder reads UB16 only)
    tags += tag(77, cstr("<xmp><zoo/></xmp>"))                 # Metadata
    tags += tag(41, struct.pack("<iiBBQQ", 1, 2, 3, 4, 5678, 0))  # ProductInfo
    tags += tag(63, bytes(range(16)))                          # DebugID uuid
    tags += tag(87, struct.pack("<Hi", 60, 0) + b"binary-zoo-data")  # DefineBinaryData
    scenedata = bytes([1]) + struct.pack("<I", 0) + cstr("scene1") + bytes([1]) + struct.pack("<I", 0) + cstr("frame1")
    tags += tag(86, scenedata)                                 # DefineSceneAndFrameLabelData
    tags += tag(24, cstr("protected"))                         # Protect
    tags += tag(999, b"unknown-tag-body")                      # unknown -> GenericTag
    tags += tag(9, rgb(255, 255, 255))                         # SetBackgroundColor
    tags += tag(43, cstr("main"))                              # FrameLabel no anchor
    tags += tag(43, cstr("badanchor") + b"\x07")               # illegal anchor (error branch)
    tags += export_assets([(1, "ZooSprite")])
    # duplicate export branches (decoder handler.error paths, all non-fatal):
    tags += export_assets([(1, "ZooSprite")])                  # redundant export
    tags += export_assets([(1, "OtherName")])                  # already exported as ZooSprite
    # NOTE: an export of another id under the same name ("already refers"
    # branch) still registers the clash in the decoder dictionary, which
    # would poison ZooSprite resolution for the scaleGrid cases; that
    # branch lives in export-clash.swf instead.
    # SymbolClass naming an already-exported sprite differently (error branch)
    tags += tag(76, struct.pack("<H", 1) + struct.pack("<H", 1) + cstr("DifferentName"))
    # second DoInitAction for sprite 1 (redefined) + one for a missing sprite
    tags += tag(59, struct.pack("<H", 1) + stop_actions())
    tags += tag(59, struct.pack("<H", 999) + stop_actions())
    # duplicate DefineScalingGrid for sprite 1 (redefined error branch)
    tags += tag(78, struct.pack("<H", 1) + rect(20, 200, 20, 200))
    tags += tag(1)
    # negative-length tag header: decoder logs an error and stops parsing here
    tags += struct.pack("<H", (999 << 6) | 0x3F) + struct.pack("<i", -1)
    tags += tag(1) + tag(0)
    return swf(tags)


def build_button7_swf():
    ops = simple_shape_ops()
    tags = define_shape(22, 10, fillstyles(22, [solid_rgb(255, 0, 0)]), linestyles_rgb([(20, (0, 0, 0))]), ops)
    rec = button_record(10, 1, {"up", "over"}, with_cxforma=False)
    tags += tag(7, struct.pack("<H", 11) + rec + b"\x00" + stop_actions())
    tags += sprite_tag(1, 1, place2(1, char_id=10, matrix=MATRIX_IDENTITY) + tag(1))
    tags += export_assets([(1, "ZooSprite"), (11, "ZooButton")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_symbol_kinds_swf():
    jpg = tiny_jpeg()
    tags = tag(6, struct.pack("<H", 10) + jpg)
    snd_flags = bits_write([(2, 4), (3, 2), (1, 1), (0, 1)])
    tags += tag(14, struct.pack("<H", 11) + snd_flags + struct.pack("<I", 1152) + b"\xff\xfb\x90\x00" + b"\x00" * 16)
    tags += define_shape(22, 12, fillstyles(22, [solid_rgb(255, 0, 0)]), linestyles_rgb([(20, (0, 0, 0))]), simple_shape_ops())
    tags += sprite_tag(13, 3, place2(1, char_id=12, matrix=MATRIX_IDENTITY) + tag(1))
    tags += morph_shape(46, 14, morph_fillstyles([morph_solid((255, 0, 0, 255), (0, 0, 255, 255))]),
                        morph_linestyles_v1([(20, 20, (0, 0, 0, 255), (255, 255, 255, 255))]))
    tags += define_font2or3(75, 15, "KindFont", nglyphs=1)
    tags += sprite_tag(1, 1, tag(1))
    tags += tag(56, struct.pack("<H", 5) +
                struct.pack("<H", 10) + cstr("BitsSym") +
                struct.pack("<H", 11) + cstr("SndSym") +
                struct.pack("<H", 13) + cstr("MultiSym") +
                struct.pack("<H", 14) + cstr("MorphSym") +
                struct.pack("<H", 15) + cstr("FontSym"))
    tags += tag(1) + tag(0)
    return swf(tags, version=9)


def build_bits_badfmt_swf():
    """DefineBitsLossless with illegal format 9: decoder throws SwfFormatException."""
    body = bytes([9]) + struct.pack("<HH", 4, 2) + zlib.compress(b"\x00" * 32)
    tags = tag(20, struct.pack("<H", 13) + body)
    tags += sprite_tag(1, 1, tag(1))
    tags += export_assets([(1, "ZooSprite")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_bits_badalpha_swf():
    """Lossless2 fmt3 with one extra data byte: decodeAlphaColorMapData throws."""
    raw = rgba(255, 0, 0, 255) + rgba(0, 0, 255, 128) + bytes([0, 1, 0, 1]) * 2 + b"\x07"
    body = bytes([3]) + struct.pack("<HH", 4, 2) + bytes([1]) + zlib.compress(raw)
    tags = tag(36, struct.pack("<H", 16) + body)
    tags += sprite_tag(1, 1, tag(1))
    tags += export_assets([(1, "ZooSprite")])
    tags += tag(1) + tag(0)
    return swf(tags)


def _button2_body_raw(next_offset_delta=0, trailing=b""):
    shape = define_shape(22, 12, fillstyles(22, [solid_rgb(255, 0, 0)]),
                         linestyles_rgb([(20, (0, 0, 0))]), simple_shape_ops())
    rec = button_record_v2(12, 1, {"up"})
    acts = stop_actions()
    body = struct.pack("<H", 11) + b"\x00" + struct.pack("<H", 1) + rec + b"\x00"
    body += struct.pack("<H", 4 + len(acts) + next_offset_delta) + b"\x00\x00" + acts
    body += struct.pack("<H", 0) + b"\x02\x00" + acts + trailing
    return shape + tag(34, body)


def build_button2_badoffset_swf():
    tags = _button2_body_raw(next_offset_delta=2)
    tags += sprite_tag(1, 1, tag(1))
    tags += export_assets([(1, "ZooSprite"), (11, "ZooButton")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_button2_trailing_swf():
    tags = _button2_body_raw(trailing=b"\x07")
    tags += sprite_tag(1, 1, tag(1))
    tags += export_assets([(1, "ZooSprite"), (11, "ZooButton")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_export_clash_swf():
    """ExportAssets registers a second character under an existing name:
    decoder 'already refers' error branch (and the name then resolves to
    the later character)."""
    tags = tag(87, struct.pack("<Hi", 60, 0) + b"binary-zoo-data")
    tags += sprite_tag(1, 1, tag(1))
    tags += export_assets([(1, "ZooSprite")])
    tags += export_assets([(60, "ZooSprite")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_scalinggrid_missing_swf():
    """DefineScalingGrid targeting a nonexistent character: decoder catches,
    returns null, and decodeTags then NPEs on the null tag (reference bug)."""
    tags = sprite_tag(1, 1, tag(1))
    tags += tag(78, struct.pack("<H", 999) + rect(20, 200, 20, 200))
    tags += export_assets([(1, "ZooSprite")])
    tags += tag(1) + tag(0)
    return swf(tags)


def build_debugger2_v5_swf():
    tags = tag(64, struct.pack("<H", 0) + cstr("secret2"))
    tags += sprite_tag(1, 1, tag(1))
    tags += export_assets([(1, "ZooSprite")])
    tags += tag(1) + tag(0)
    return swf(tags, version=5)


def to_cws(fws: bytes) -> bytes:
    assert fws[:3] == b"FWS"
    version = fws[3]
    body = fws[8:]
    comp = zlib.compress(body)
    total = 8 + len(comp)
    return b"CWS" + bytes([version]) + struct.pack("<I", total) + comp


# --- MP3 hand-crafted frames --------------------------------------------------
# Tables copied from flex2/compiler/media/SoundTranscoder.java so generator
# frame lengths align exactly with countFrames().

MP3_FREQUENCIES = [
    [11025, 0, 22050, 44100],
    [12000, 0, 24000, 48000],
    [8000, 0, 16000, 32000],
    [0, 0, 0, 0],
]
MP3_BITRATES = [
    [0, 0, 0, 0, 0], [32, 32, 32, 32, 8], [64, 48, 40, 48, 16], [96, 56, 48, 56, 24],
    [128, 64, 56, 64, 32], [160, 80, 64, 80, 40], [192, 96, 80, 96, 48], [224, 112, 96, 112, 56],
    [256, 128, 112, 128, 64], [288, 160, 128, 144, 80], [320, 192, 160, 160, 96],
    [352, 224, 192, 176, 112], [384, 256, 224, 192, 128], [416, 320, 256, 224, 144],
    [448, 384, 320, 256, 160], [-1, -1, -1, -1, -1],
]
MP3_BITRATE_INDICES = [[-1, 4, 4, 3], [-1, -1, -1, -1], [-1, 4, 4, 3], [-1, 2, 1, 0]]


def mp3_frame(version, layer, bits, rate_idx, padding, channel_mode, fill=0):
    """version: 3=MPEG1 2=MPEG2 0=MPEG2.5; layer: 1=III 2=II 3=I."""
    b1 = 0xE0 | (version << 3) | (layer << 1) | 1
    b2 = (bits << 4) | (rate_idx << 2) | (padding << 1)
    b3 = channel_mode << 6
    bitrate_index = MP3_BITRATE_INDICES[version][layer]
    bitrate = MP3_BITRATES[bits][bitrate_index] * 1000 if bitrate_index != -1 else -1
    freq = MP3_FREQUENCIES[rate_idx][version]
    if bitrate <= 0 or freq == 0:
        length = 16  # bad frames: fixed short payload; countFrames skips by 1s
    elif layer == 3:
        length = (12 * bitrate // freq + padding) * 4
    else:
        length = 144 * bitrate // freq + padding
    hdr = bytes([0xFF, b1, b2, b3])
    payload = bytes([fill]) * max(0, length - 4)
    return hdr + payload


def build_mp3s():
    out = {}
    f1 = mp3_frame(3, 1, 9, 0, 0, 0) + mp3_frame(3, 1, 9, 0, 1, 0) + mp3_frame(3, 1, 5, 0, 0, 3)
    out["v1_mono_stereo.mp3"] = f1
    out["v25_11025.mp3"] = mp3_frame(0, 1, 9, 0, 0, 3) * 3
    out["v2_22050.mp3"] = mp3_frame(2, 1, 9, 0, 1, 1) * 2 + mp3_frame(2, 2, 8, 0, 0, 2)
    out["v1_layer1.mp3"] = mp3_frame(3, 3, 4, 0, 0, 0) * 3
    # junk prefix + false sync, then a reserved-version frame (version=1 =>
    # bitrateIndex -1 => countFrames skips it) and a reserved-rate frame
    # (rate_idx=3 => freq 0 => skipped) between good frames.
    junk = b"ID3\x03\x00\x00\x00\x00\x00\xff\x00noise" + f1
    junk += mp3_frame(1, 1, 9, 0, 0, 0, fill=0)
    junk += mp3_frame(3, 1, 9, 3, 0, 0, fill=0)
    junk += f1
    out["junk_and_bad_frames.mp3"] = junk
    # one stray byte between frames (exercises countFrames resync)
    fr = mp3_frame(3, 1, 9, 0, 0, 0)
    out["stray_byte.mp3"] = fr + b"\x42" + fr + fr
    # 48000 Hz first frame -> UnsupportedSamplingRate
    out["badrate_48000.mp3"] = mp3_frame(3, 1, 9, 1, 0, 0)
    # no sync at all -> NotInMP3Format
    out["tiny.mp3"] = b"abc"
    return out


# --- images / svg / wav ---------------------------------------------------------

def build_images():
    from PIL import Image
    out = {}

    def png_bytes(im, **kw):
        buf = io.BytesIO(); im.save(buf, format="PNG", **kw); return buf.getvalue()

    def jpg_bytes(im, **kw):
        buf = io.BytesIO(); im.save(buf, format="JPEG", **kw); return buf.getvalue()

    def gif_bytes(im, **kw):
        buf = io.BytesIO(); im.save(buf, format="GIF", **kw); return buf.getvalue()

    out["gray.png"] = png_bytes(Image.new("L", (8, 8), 128))
    pal = Image.new("P", (8, 8)); pal.putpalette([255, 0, 0, 0, 255, 0] + [0, 0, 0] * 254)
    pal.paste(0, (0, 0, 8, 8)); pal.paste(1, (2, 2, 6, 6))
    out["palette.png"] = png_bytes(pal, transparency=0)
    out["onebit.png"] = png_bytes(Image.new("1", (8, 8), 1))
    try:
        out["interlaced.png"] = png_bytes(Image.new("RGBA", (8, 8), (10, 20, 30, 200)), interlace=1)
    except Exception:
        out["interlaced.png"] = png_bytes(Image.new("RGBA", (8, 8), (10, 20, 30, 200)))
    out["gray.jpg"] = jpg_bytes(Image.new("L", (16, 16), 90))
    out["progressive.jpg"] = jpg_bytes(Image.new("RGB", (16, 16), (90, 120, 30)), progressive=True)
    try:
        out["cmyk.jpg"] = jpg_bytes(Image.new("CMYK", (16, 16), (10, 20, 30, 40)))
    except Exception:
        pass
    out["interlaced.gif"] = gif_bytes(pal.copy(), interlace=True)
    frame1 = Image.new("P", (8, 8)); frame1.putpalette(pal.getpalette())
    frame2 = Image.new("P", (8, 8)); frame2.putpalette(pal.getpalette())
    out["animated.gif"] = gif_bytes(frame1, save_all=True, append_images=[frame2], duration=100, loop=0)
    buf = io.BytesIO()
    Image.new("RGB", (8, 8), (40, 80, 120)).save(buf, format="JPEG2000")
    out["photo.jp2"] = buf.getvalue()
    return out


def build_wav():
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(22050)
        w.writeframes(b"\x00\x00" * 1102)
    return buf.getvalue()


RICH_SVG = """<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="120" height="90" viewBox="0 0 120 90">
  <defs>
    <linearGradient id="lg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#ff0000"/>
      <stop offset="0.5" stop-color="#00ff00" stop-opacity="0.6"/>
      <stop offset="1" stop-color="#0000ff"/>
    </linearGradient>
    <radialGradient id="rg" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="#ffffff"/>
      <stop offset="1" stop-color="#000000"/>
    </radialGradient>
    <clipPath id="clip1"><rect x="10" y="10" width="40" height="30"/></clipPath>
    <pattern id="pat" width="8" height="8" patternUnits="userSpaceOnUse">
      <rect x="0" y="0" width="4" height="4" fill="#123456"/>
    </pattern>
    <rect id="urect" x="0" y="0" width="10" height="8" fill="#123456"/>
  </defs>
  <rect x="2" y="2" width="116" height="86" fill="url(#lg)" stroke="#000000" stroke-width="2"/>
  <circle cx="30" cy="30" r="12" fill="url(#rg)" opacity="0.8"/>
  <ellipse cx="70" cy="30" rx="18" ry="9" fill="none" stroke="#ff00ff" stroke-dasharray="4 2"/>
  <line x1="5" y1="80" x2="60" y2="50" stroke="#00ffff" stroke-width="3"/>
  <polyline points="10,70 30,60 50,70 70,60" fill="none" stroke="#ffff00"/>
  <polygon points="80,60 100,80 90,50" fill="url(#pat)"/>
  <path d="M10,45 C30,20 50,70 80,40 Q90,30 100,45 A5,5 0 1 1 95,55 Z" fill="#336699" fill-opacity="0.7" stroke="#000000"/>
  <g transform="translate(15,5) rotate(20 10 10) scale(1.2)">
    <rect x="0" y="0" width="20" height="12" fill="#ff8800"/>
  </g>
  <g clip-path="url(#clip1)"><circle cx="30" cy="25" r="18" fill="#00ff88"/></g>
  <text x="10" y="88" font-family="serif" font-size="10" fill="#000000">Zoo</text>
  <image x="95" y="5" width="16" height="16" xlink:href="dot.png"/>
  <image x="70" y="65" width="16" height="16" xlink:href="dot.jpg"/>
  <use xlink:href="#urect" x="5" y="5"/>
  <use xlink:href="#urect" x="40" y="60"/>
</svg>
"""

PLAIN_SVG = """<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24">
  <rect x="2" y="2" width="20" height="20" fill="#336699"/>
  <circle cx="12" cy="12" r="6" fill="#ffcc00"/>
</svg>
"""


# --- fonts ----------------------------------------------------------------------

def build_font_assets():
    font_ttf = pathlib.Path("/usr/share/fonts/noto/NotoSansTest-Regular.ttf")
    if not font_ttf.is_file():
        font_ttf = ROOT / "cases/media/_assets/font.ttf"
    ttf = font_ttf.read_bytes()
    # Subset CFF OTF (SourceCodePro) so the fixture stays ~3 KB; if fontTools
    # is unavailable fall back to the small system symbol OTF.
    otf = None
    try:
        from fontTools import subset
        src = pathlib.Path("/usr/share/fonts/adobe-source-code-pro/SourceCodePro-Regular.otf")
        if src.is_file():
            f = subset.load_font(str(src), subset.Options())
            ss = subset.Subsetter(options=subset.Options())
            ss.populate(text="ABCabc012 ")
            ss.subset(f)
            buf = io.BytesIO(); f.save(buf); otf = buf.getvalue()
    except Exception:
        otf = None
    if otf is None:
        otf = pathlib.Path("/usr/share/fonts/OTF/PowerlineSymbols.otf").read_bytes()
    return ttf, otf


# --- SWC variants -----------------------------------------------------------------

LIB_SOURCES = {
    "mylib/Alpha.as": """package mylib {
public class Alpha {
    public function Alpha() {}
    public function make():Object { var v:Vector.<int> = new Vector.<int>(); return v; }
}
}
""",
    "mylib/Beta.as": """package mylib {
public class Beta extends Alpha {
    public function Beta() { super(); }
}
}
""",
    "mylib/Gamma.as": """package mylib {
public class Gamma {
    public static function hi():String { return "gamma"; }
}
}
""",
}

DELTA_SOURCE = """package delta {
import mylib.Alpha;
public class Delta extends Alpha {
    public function Delta() { super(); }
    public static function hi():String { return "delta"; }
}
}
"""


def compc_build(work: pathlib.Path, sources: dict, classes: list[str], out_name: str, extra_args=None) -> bytes:
    work.mkdir(parents=True, exist_ok=True)
    for rel, content in sources.items():
        p = work / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content)
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    env["JACOCO_AGENT"] = ""
    env["FLEX_HOME"] = str(FLEX_HOME)
    env["PLAYERGLOBAL_HOME"] = str(FLEX_HOME / "frameworks/libs/player")
    env["LC_ALL"] = "C"
    wrapper = ROOT / "compc-jacoco.sh"
    cmd = [str(wrapper), str(work / "unused.exec"), "-source-path=.", f"-output={out_name}",
           "-compute-digest", *(extra_args or []), "-include-classes", *classes]
    proc = subprocess.run(cmd, cwd=work, env=env, capture_output=True, text=True, timeout=300)
    if proc.returncode != 0:
        raise SystemExit(f"compc base build failed rc={proc.returncode}:\n{proc.stdout}\n{proc.stderr}")
    return (work / out_name).read_bytes()


def rezipped(base_swc: bytes, catalog: str, extra_files: dict, stored=False, comment=None):
    zin = zipfile.ZipFile(io.BytesIO(base_swc))
    library = zin.read("library.swf")
    buf = io.BytesIO()
    zout = zipfile.ZipFile(buf, "w", zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED)
    zi = zipfile.ZipInfo("catalog.xml", date_time=(2024, 1, 1, 0, 0, 0))
    zi.compress_type = zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED
    if comment is not None:
        zi.comment = comment.encode()
    # UT extra field (timestamp) on catalog entry: header(4) + flags(1) + mtime(4)
    zi.extra = struct.pack("<HHB", 0x5455, 5, 1) + struct.pack("<I", 1704067200)
    zout.writestr(zi, catalog.encode())
    if stored:
        zout.writestr("assets/", b"")
    li = zipfile.ZipInfo("library.swf", date_time=(2024, 1, 1, 0, 0, 0))
    li.compress_type = zi.compress_type
    li.external_attr = 0o100644 << 16
    zout.writestr(li, library)
    for name, data in extra_files.items():
        zout.writestr(name, data)
    zout.close()
    return buf.getvalue()


def build_swcs(out: pathlib.Path, icon_png: bytes):
    tmp = out / "_swcbuild"
    base = compc_build(tmp / "base", LIB_SOURCES, ["mylib.Alpha", "mylib.Beta", "mylib.Gamma"], "base.swc")
    delta = compc_build(tmp / "delta", {"delta/Delta.as": DELTA_SOURCE}, ["delta.Delta"], "delta.swc",
                        extra_args=[f"-library-path={tmp / 'base' / 'base.swc'}"])
    zin = zipfile.ZipFile(io.BytesIO(base))
    catalog = zin.read("catalog.xml").decode()
    swcs = out / "swcs"
    swcs.mkdir(parents=True, exist_ok=True)

    def write(name, data):
        (swcs / name).write_bytes(data)
        print(f"swcs/{name:28} {len(data):7} bytes")

    # v1.0: older lib version, dot-format defs, all feature elements
    cat10 = catalog.replace('<swc version="1.2" />', '<swc version="1.0" />')
    cat10 = cat10.replace("<feature-script-deps />",
                          "<feature-debug /><feature-external-deps /><feature-script-deps />"
                          "<feature-components /><feature-files />")
    for colon, dot in [("mylib:Alpha", "mylib.Alpha"), ("mylib:Beta", "mylib.Beta"),
                       ("mylib:Gamma", "mylib.Gamma")]:
        cat10 = cat10.replace(f'id="{colon}"', f'id="{dot}"')
    write("cat10.swc", rezipped(base, cat10, {}))

    # v1.1: digests moved to top level (after libraries), signed+unsigned
    cat11 = catalog.replace('<swc version="1.2" />', '<swc version="1.1" />')
    digest_block = """      <digests>
        <digest type="SHA-256" signed="false" value="3b204b09801edc56f4435c97d5bfde9891eaac4ee70567f2c6536bb54cd428e4"   />
      </digests>
"""
    cat11 = cat11.replace(digest_block, "")
    cat11 = cat11.replace("  <files>", """  <digests>
    <digest type="SHA-256" signed="false" value="3b204b09801edc56f4435c97d5bfde9891eaac4ee70567f2c6536bb54cd428e4" />
    <digest type="SHA-256" signed="true" value="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" />
    <digest type="MD5" signed="false" value="0123456789abcdef0123456789abcdef" />
  </digests>
  <files>""")
    write("cat11.swc", rezipped(base, cat11, {}))

    # v1.3 (newer than compiler 1.2): unknown elements tolerated everywhere
    cat13 = catalog.replace('<swc version="1.2" />', '<swc version="1.3" />')
    cat13 = cat13.replace("<feature-files />",
                          '<feature-files /><feature-from-the-future required="false" />')
    cat13 = cat13.replace("  <libraries>", '  <futureTopLevel attr="x">text</futureTopLevel>\n  <libraries>')
    cat13 = cat13.replace("<library path=\"library.swf\">",
                          '<library path="library.swf">\n      <futureInLibrary />')
    cat13 = cat13.replace('<script name="mylib/Alpha"',
                          '<futureInScript />\n      <script name="mylib/Alpha"')
    # unknown inside Alpha script element (after its first def)
    cat13 = cat13.replace('<def id="mylib:Alpha" />',
                          '<def id="mylib:Alpha" /><futureScriptChild />')
    cat13 = cat13.replace("</libraries>", "  <futureAfterLibraries />\n  </libraries>")
    write("cat13.swc", rezipped(base, cat13, {}))

    # v1.2 full: components+icons, files, ext, keep-as3-metadata, extra digest
    cat12 = catalog
    cat12 = cat12.replace("<feature-script-deps />",
                          "<feature-debug /><feature-external-deps /><feature-script-deps />"
                          "<feature-components /><feature-files />")
    components = """  <components>
    <component className="mylib.Alpha" name="Alpha" uri="http://mylib.example" icon="assets/icon.png" docs="docs/alpha.html" preview="assets/icon.png" />
    <component className="mylib.Beta" name="Beta" />
  </components>
"""
    cat12 = cat12.replace("  <libraries>", components + "  <libraries>")
    cat12 = cat12.replace('<script name="mylib/Beta"',
                          '<script name="mylib/Beta"')
    cat12 = cat12.replace('<def id="mylib:Beta" />',
                          '<def id="mylib:Beta" /><keep-as3-metadata><metadata name="Bindable" /><metadata name="ResourceBundle" /></keep-as3-metadata>')
    cat12 = cat12.replace('<def id="mylib:Alpha" />',
                          '<def id="mylib:Alpha" /><ext id="mylib:Alpha" />')
    cat12 = cat12.replace('<digest type="SHA-256" signed="false" value="3b204b09801edc56f4435c97d5bfde9891eaac4ee70567f2c6536bb54cd428e4"   />',
                          '<digest type="SHA-256" signed="false" value="3b204b09801edc56f4435c97d5bfde9891eaac4ee70567f2c6536bb54cd428e4" />\n'
                          '        <digest type="SHA-256" signed="true" value="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" />')
    cat12 = cat12.replace("  <files>\n  </files>",
                          '  <files>\n    <file path="assets/icon.png" mod="1704067200000" />\n'
                          '    <file path="extra.txt" mod="1704067200000" />\n  </files>')
    extra = {"assets/icon.png": icon_png, "extra.txt": b"synth2 extra file\n"}
    write("cat12full.swc", rezipped(base, cat12, extra))
    write("zipstored.swc", rezipped(base, cat12, extra, stored=True, comment="synth2 stored entry"))
    write("base.swc", base)
    write("delta.swc", delta)
    write("decoy.genswc", delta)

    # required unknown feature (error case)
    catbad = catalog.replace("<feature-files />",
                             '<feature-files /><feature-bogus required="true" />')
    write("catbadfeature.swc", rezipped(base, catbad, {}))

    # exploded directory SWC (dirswc case): catalog12 + a missing-file entry
    catdir = cat12.replace('<file path="extra.txt" mod="1704067200000" />',
                           '<file path="extra.txt" mod="1704067200000" />\n'
                           '    <file path="ghost.txt" mod="1704067200000" />')
    d = swcs / "libdir"
    (d / "assets").mkdir(parents=True, exist_ok=True)
    (d / "catalog.xml").write_text(catdir)
    (d / "library.swf").write_bytes(zin.read("library.swf"))
    (d / "extra.txt").write_bytes(b"synth2 extra file\n")
    (d / "assets" / "icon.png").write_bytes(icon_png)
    print("swcs/libdir/ (directory SWC)")

    # library-path directory of SWCs (dirpath case)
    libs = swcs / "libs"
    (libs / "sub").mkdir(parents=True, exist_ok=True)
    (libs / "libalpha.swc").write_bytes(base)
    (libs / "libdelta.swc").write_bytes(delta)
    (libs / "decoy.genswc").write_bytes(delta)
    (libs / "sub" / "inner.swc").write_bytes(delta)
    (libs / "notes.txt").write_text("not a swc\n")
    print("swcs/libs/ (library-path directory)")

    shutil.rmtree(tmp, ignore_errors=True)
    return base


# --- main -------------------------------------------------------------------------

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=pathlib.Path, default=ASSETS)
    ap.add_argument("--skip-swcs", action="store_true", help="do not rebuild SWC variants via compc")
    args = ap.parse_args()
    out = args.out
    (out / "swf").mkdir(parents=True, exist_ok=True)
    (out / "audio").mkdir(parents=True, exist_ok=True)
    (out / "img").mkdir(parents=True, exist_ok=True)
    (out / "svg").mkdir(parents=True, exist_ok=True)
    (out / "fonts").mkdir(parents=True, exist_ok=True)

    ttf, otf = build_font_assets()
    (out / "fonts" / "font.ttf").write_bytes(ttf)
    (out / "fonts" / "font.otf").write_bytes(otf)
    print(f"font.otf {len(otf)} bytes")

    zoos = {
        "shapes.swf": build_shapes_swf(),
        "bits.swf": build_bits_swf(),
        "fonts.swf": build_fonts_swf(otf),
        "buttons.swf": build_buttons_swf(),
        "sprite-modes.swf": build_sprite_modes_swf(),
        "button7.swf": build_button7_swf(),
        "symbol-kinds.swf": build_symbol_kinds_swf(),
        "bits-badfmt.swf": build_bits_badfmt_swf(),
        "bits-badalpha.swf": build_bits_badalpha_swf(),
        "button2-badoffset.swf": build_button2_badoffset_swf(),
        "button2-trailing.swf": build_button2_trailing_swf(),
        "debugger2-v5.swf": build_debugger2_v5_swf(),
        "scalinggrid-missing.swf": build_scalinggrid_missing_swf(),
        "export-clash.swf": build_export_clash_swf(),
        "bad-sig.swf": b"NOPE not a swf file at all, just junk bytes........",
    }
    zoos["bits-cws.swf"] = to_cws(zoos["bits.swf"])
    for name, data in zoos.items():
        (out / "swf" / name).write_bytes(data)
        print(f"swf/{name:22} {len(data):6} bytes")

    for name, data in build_mp3s().items():
        (out / "audio" / name).write_bytes(data)
        print(f"audio/{name:26} {len(data):6} bytes")
    (out / "audio" / "tone.wav").write_bytes(build_wav())

    images = build_images()
    for name, data in images.items():
        (out / "img" / name).write_bytes(data)
        print(f"img/{name:22} {len(data):6} bytes")

    # PNG bytes under a .ttf name: FontManager rejects it (UnableToBuildFont path)
    (out / "fonts" / "corrupt.ttf").write_bytes(images["gray.png"])
    (out / "svg" / "rich.svg").write_text(RICH_SVG)
    (out / "svg" / "plain.svg").write_text(PLAIN_SVG)
    (out / "svg" / "dot.png").write_bytes(images["gray.png"])
    (out / "svg" / "dot.jpg").write_bytes(images["gray.jpg"])
    buf = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=buf, mtime=0) as gz:
        gz.write(PLAIN_SVG.encode())
    (out / "svg" / "plain.svgz").write_bytes(buf.getvalue())
    (out / "svg" / "tiny.svg").write_bytes(b"<s")
    print("svg/plain.svgz", len(buf.getvalue()), "bytes (gzipped)")

    icon_png = images["gray.png"]
    if not args.skip_swcs:
        build_swcs(out, icon_png)
    for p in sorted(out.rglob("*")):
        if p.is_file():
            print(f"{p.relative_to(out)} {p.stat().st_size}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())




