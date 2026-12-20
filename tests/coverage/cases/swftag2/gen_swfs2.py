"""Deterministic minimal SWF fixtures for a second TagDecoder/ActionDecoder/MovieMetaData pass.

# /// script
# requires-python = ">=3.11"
# ///
Writes uncompressed FWS files whose tag streams drive the decode* methods that
remained missed in ~/tmp/reach/missed-reachable.tsv after the
first swftag script. Bodies are minimal but structurally consistent so the Java decoders
enter their tag-specific branches. No fixture/fingerprint files are touched.
"""
from __future__ import annotations

import pathlib
import struct
import sys
import zlib


# ---------- bit / primitive helpers ----------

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


def matrix() -> bytes:
    # no scale, no rotate, 0 translate bits -> 1 byte
    return b"\x00"


def cxform(with_alpha=False) -> bytes:
    # hasAdd=0, hasMul=0 -> 1 byte
    return b"\x00"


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


# ---------- shape helpers ----------

def fill_styles(entries: list[bytes]) -> bytes:
    if len(entries) >= 0xFF:
        return b"\xff" + struct.pack("<H", len(entries)) + b"".join(entries)
    return bytes([len(entries)]) + b"".join(entries)


def line_styles(entries: list[bytes]) -> bytes:
    return fill_styles(entries)


def shape_records() -> bytes:
    # one fill/line-bit-count byte, then a single EndShapeRecord (all state bits 0)
    return b"\x00\x00"


def zpad(n: int = 32) -> bytes:
    # decodeShape may read a few bytes past the nominal style tables; padding
    # keeps the tag length >= consumed so following tag headers stay aligned.
    return b"\x00" * n


# ---------- action helpers ----------

def act_simple(op: int) -> bytes:
    return bytes([op])


def act_len(op: int, payload: bytes) -> bytes:
    return bytes([op]) + struct.pack("<H", len(payload)) + payload


def push_payload() -> bytes:
    # one entry per Push type: string, float, null, undefined, register,
    # boolean, double, integer, cpool8, cpool16
    p = bytearray()
    p += b"\x00" + string("s")
    p += b"\x01" + struct.pack("<I", 0)
    p += b"\x02"
    p += b"\x03"
    p += b"\x04" + b"\x01"
    p += b"\x05" + b"\x01"
    p += b"\x06" + struct.pack("<II", 0, 0)
    p += b"\x07" + struct.pack("<I", 1)
    p += b"\x08" + b"\x00"
    p += b"\x09" + struct.pack("<H", 0)
    return bytes(p)


def action_stream() -> bytes:
    simple = [
        0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D,
        0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x17, 0x18,
        0x1C, 0x1D, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
        0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34,
        0x35, 0x36, 0x37, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40,
        0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A,
        0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54,
        0x55, 0x5F, 0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67,
        0x68, 0x69, 0x77,
    ]
    # length-carrying actions, with correctly sized payloads
    with_len = [
        act_len(0x81, struct.pack("<H", 5)),                       # GotoFrame
        act_len(0x83, string("u") + string("t")),                  # GetURL
        act_len(0x87, b"\x01"),                                    # StoreRegister
        act_len(0x88, struct.pack("<H", 2) + string("a") + string("b")),  # ConstantPool
        act_len(0x89, b"\x01"),                                    # StrictMode
        act_len(0x8A, struct.pack("<H", 1) + b"\x00"),             # WaitForFrame
        act_len(0x8B, string("t")),                                # SetTarget
        act_len(0x8C, string("l")),                                # GotoLabel
        act_len(0x8D, b"\x00"),                                    # WaitForFrame2
        act_len(0x94, struct.pack("<H", 0)),                       # With
        act_len(0x96, push_payload()),                             # Push
        act_len(0x99, struct.pack("<h", 0)),                       # Jump
        act_len(0x9A, b"\x01"),                                    # GetURL2
        act_len(0x9D, struct.pack("<h", 0)),                       # If
        act_len(0x9F, b"\x00"),                                    # GotoFrame2
        act_len(0xF0, b"\x01\x02"),                                # Unknown opcode
    ]
    # DefineFunction (0x9B): payload = name + count + params + codeSize;
    # decoded body follows codeSize and is consumed by the nested decode().
    df_payload = string("f") + struct.pack("<H", 1) + string("p") + struct.pack("<H", 1)
    with_len.append(act_len(0x9B, df_payload) + b"\x00")
    # DefineFunction2 (0x8E): name + count + regCount + flags + paramRegs +
    # params + codeSize; decoded body follows.
    df2_payload = (string("g") + struct.pack("<H", 1) + b"\x02"
                   + struct.pack("<H", 0) + b"\x01" + string("q") + struct.pack("<H", 1))
    with_len.append(act_len(0x8E, df2_payload) + b"\x00")
    # Try (0x8F): flags + try/catch/finally sizes + catch name (no register).
    try_payload = b"\x00" + struct.pack("<HHH", 0, 0, 0) + b"\x00"
    with_len.append(act_len(0x8F, try_payload))
    # Call (0x9E) has the high bit but no length; the two bytes are read as len.
    call_rec = b"\x9e\x00\x00"

    out = bytearray()
    for op in simple:
        out += act_simple(op)
    for rec in with_len:
        out += rec
    out += call_rec
    out += b"\x00"  # End action (must be last)
    return bytes(out)


def do_action(actions: bytes | None = None) -> bytes:
    return tag(12, action_stream() if actions is None else actions)


# ---------- individual fixture builders ----------

def build_shapes() -> bytes:
    solid1 = fill_styles([b"\x00" + b"\x11\x22\x33"])
    solid3 = fill_styles([b"\x00" + b"\x11\x22\x33\x44"])
    shape_base = solid1 + line_styles([]) + shape_records() + zpad()
    shape3 = solid3 + line_styles([]) + shape_records() + zpad()

    s1 = tag(2, struct.pack("<H", 101) + rect(0, 0, 10, 10) + shape_base)
    s2 = tag(22, struct.pack("<H", 102) + rect(0, 0, 10, 10) + shape_base)
    s3 = tag(32, struct.pack("<H", 103) + rect(0, 0, 10, 10) + shape3)
    s4 = tag(83, struct.pack("<H", 104) + rect(0, 0, 10, 10) + rect(0, 0, 10, 10)
             + bits([(0, 5), (0, 1), (0, 1), (0, 1)]) + shape3)

    morph_body = (struct.pack("<H", 105) + rect(0, 0, 10, 10) + rect(0, 0, 10, 10)
                  + struct.pack("<I", 0)
                  + fill_styles([
                      b"\x00" + b"\x11\x22\x33\x44" + b"\x55\x66\x77\x88",
                      b"\x10\x00\x00\x01\x00\x11\x22\x33\x44\x00\x55\x66\x77\x88",
                  ]) + line_styles([]) + shape_records() + zpad())
    m1 = tag(46, morph_body)
    morph2_body = (struct.pack("<H", 106) + rect(0, 0, 10, 10) + rect(0, 0, 10, 10)
                   + rect(0, 0, 10, 10) + rect(0, 0, 10, 10)
                   + bits([(0, 6), (0, 1), (0, 1)])
                   + struct.pack("<I", 0)
                   + fill_styles([b"\x00" + b"\x11\x22\x33\x44" + b"\x55\x66\x77\x88"])
                   + line_styles([struct.pack("<HH", 1, 2) + b"\x00" * 10])
                   + shape_records() + zpad())
    m2 = tag(84, morph2_body)
    return swf(s1 + s2 + s3 + s4 + m1 + m2 + end())


def build_fonts() -> bytes:
    # DefineFont (glyph table with 1 glyph; zero offsets mean empty glyphs)
    font1 = tag(10, struct.pack("<H", 201) + struct.pack("<H", 1) + struct.pack("<HH", 0, 0))
    # FontInfo / FontInfo2: id + length-prefixed name + flags + code table.
    # readLengthString() needs a length byte >= 1 (it trims the trailing NUL).
    lname = lambda s: bytes([len(s) + 1]) + s.encode() + b"\x00"
    fontinfo = tag(13, struct.pack("<H", 201) + lname("F") + b"\x00" + b"\x00\x41\x42")
    # DefineFontInfo2 sets wideCodes (bit 0) and a language code.
    fontinfo2 = tag(62, struct.pack("<H", 201) + lname("F") + b"\x01" + b"\x00"
                    + struct.pack("<HH", 0x41, 0x42))
    # DefineFont2/3: id + flags + langCode + length-prefixed name + numGlyphs(0)
    f2_body = (struct.pack("<H", 202) + b"\x00" + b"\x00" + lname("F2")
               + struct.pack("<H", 0))
    font2 = tag(48, f2_body)
    f3_body = (struct.pack("<H", 203) + b"\x00" + b"\x00" + lname("F3")
               + struct.pack("<H", 0))
    font3 = tag(75, f3_body)
    # DefineFont2 with 1 glyph, layout and a kerning record: exercises
    # decodeGlyph, decodeKerningRecord and the layout branches.
    gbody = (struct.pack("<H", 205) + b"\x84" + b"\x00" + lname("FG")
             + struct.pack("<H", 1) + struct.pack("<H", 2) + struct.pack("<H", 3)
             + b"\x00"                 # glyph shape: one nibble byte (count == 1)
             + struct.pack("<H", 0x41)  # code table (wideCodes)
             + struct.pack("<hhh", 10, -2, 0) + struct.pack("<h", 8)
             + rect(0, 0, 0, 0)
             + struct.pack("<H", 1) + struct.pack("<HHh", 1, 2, -3))
    font_glyph = tag(48, gbody)
    # DefineFont4: id + flags + name + font data
    font4 = tag(91, struct.pack("<H", 204) + b"\x00" + string("F4") + b"\x00" * 4)
    # DefineFontAlignZones: id + flags + zone records (all zero)
    align = tag(73, struct.pack("<H", 203) + b"\x00" + b"\x00" * 4)
    # CSMTextSettings: id + flags + fixed values
    csm = tag(74, struct.pack("<H", 202) + b"\x00" + b"\x00" * 8 + b"\x00")
    # DefineFontName: id + name + copyright
    fname = tag(88, struct.pack("<H", 202) + string("Name") + string("Copy"))
    return swf(font1 + fontinfo + fontinfo2 + font2 + font3 + font_glyph + font4
               + align + csm + fname + end())


def build_text() -> bytes:
    # DefineText / DefineText2 with text records and glyph entries
    glyphs = struct.pack("<H", 301) + rect(0, 0, 40, 10) + matrix()
    # glyphBits / advanceBits are single bytes (not u16)
    textrec = b"\x01\x00\x00\x00"  # one record (no flags, 0 glyphs) + record-list terminator
    t1 = tag(11, glyphs + b"\x00\x00" + textrec + zpad(8))
    t2 = tag(33, struct.pack("<H", 302) + rect(0, 0, 40, 10) + matrix()
             + b"\x00\x00" + textrec + zpad(8))
    # DefineFont3 to resolve the edit-text font reference
    lname = lambda s: bytes([len(s) + 1]) + s.encode() + b"\x00"
    font3 = tag(75, struct.pack("<H", 304) + b"\x00" + b"\x00" + lname("F3")
                + struct.pack("<H", 0))
    # DefineEditText: hasText + hasTextColor + hasFont (byte 1), hasLayout (byte 2)
    edit_flags = b"\x85\x20"
    edit = tag(37, struct.pack("<H", 303) + rect(0, 0, 40, 10) + edit_flags
               + struct.pack("<H", 304) + struct.pack("<H", 12) + b"\x11\x22\x33\x44"
               + b"\x00" + b"\x00\x00\x00\x00\x00\x00\x00\x00\x00"  # layout
               + string("v") + string("hello"))
    return swf(t1 + t2 + font3 + edit + end())


def build_audio() -> bytes:
    # DefineSound (id, flags, sample count, data)
    sound = tag(14, struct.pack("<H", 401) + b"\x00" + struct.pack("<I", 0) + b"\x00" * 8)
    # StartSound references that sound, with a SoundInfo payload
    start = tag(15, struct.pack("<H", 401) + b"\x00")
    # SoundStreamHead and SoundStreamHead2: 4-byte body (flags + sample count)
    head = tag(18, b"\x00\x00\x00\x00")
    head2 = tag(45, b"\x00\x00\x00\x00")
    block = tag(19, b"\x00" * 8)
    # DefineButton2 (a DefineButton subclass) so the sound/cxform tags can
    # resolve it in the dictionary. DefineButton v1 itself throws in the SDK.
    button2 = tag(34, struct.pack("<H", 402) + b"\x00" + struct.pack("<H", 0) + b"\x00")
    # ButtonSound: button id + four sound slots; one carries a SoundInfo with
    # loop + envelope flags to exercise those branches.
    bsound = (tag(17, struct.pack("<H", 402) + struct.pack("<H", 401)
                  + b"\x0c" + struct.pack("<H", 0) + b"\x00"
                  + struct.pack("<HHH", 0, 0, 0)))
    bcxform = tag(23, struct.pack("<H", 402) + b"\x00")
    return swf(sound + start + head + head2 + block + button2 + bsound + bcxform + end())


def build_buttons() -> bytes:
    # a shape to serve as the button record's referenced character
    shape = tag(2, struct.pack("<H", 503) + rect(0, 0, 10, 10)
                + fill_styles([]) + line_styles([]) + shape_records() + zpad())
    # DefineButton2 with a button record and conditional actions.
    # button record: 1 byte flags (up=1), id=503, depth, matrix, cxforma
    brec = b"\x01" + struct.pack("<HH", 503, 1) + matrix() + cxform(True)
    actions = b"\x04\x00"  # NextFrame + End
    cond = struct.pack("<H", 4 + len(actions)) + b"\x00\x00" + actions + b"\x00\x00"
    b2_body = (struct.pack("<H", 501) + b"\x00" + struct.pack("<H", 6)
               + brec + b"\x00" + cond + b"\x00" * 4)
    b2 = tag(34, b2_body)
    # simpler DefineButton2 (no cond actions) to cover the other branch
    b2b_body = struct.pack("<H", 502) + b"\x00" + struct.pack("<H", 0) + b"\x00"
    b2b = tag(34, b2b_body)
    # DefineButton v1: the SDK dereferences condActions[0] before assigning
    # it, so parsing throws NPE. Placed last so earlier tags still decode.
    b1 = tag(7, struct.pack("<H", 504) + b"\x00" + b"\x00")
    return swf(shape + b2 + b2b + b1 + end())


def build_media() -> bytes:
    # DefineBits / JPEGTables / JPEG2 / JPEG3
    bits1 = tag(6, struct.pack("<H", 601) + b"\xff\xd8\xff\xd9")
    jpeg_tables = tag(8, b"\xff\xd8\xff\xd9")
    jpeg2 = tag(21, struct.pack("<H", 602) + b"\xff\xd8\xff\xd9")
    jpeg3_data = b"\xff\xd8"
    alpha = zlib.compress(b"\x00" * 8)
    jpeg3 = tag(35, struct.pack("<H", 603) + struct.pack("<I", len(jpeg3_data))
                + jpeg3_data + alpha)
    # Lossless bitmaps: format 3 with zlib data, format 4 with zlib data
    ll_payload = (struct.pack("<H", 604) + b"\x03" + struct.pack("<HH", 4, 1)
                  + b"\x00" + zlib.compress(b"\x00" * 7))
    lossless = tag(20, ll_payload)
    ll2_payload = (struct.pack("<H", 605) + b"\x05" + struct.pack("<HH", 1, 1)
                   + zlib.compress(b"\x00" * 4))
    lossless2 = tag(36, ll2_payload)
    # Lossless2 with a colour-map table: drives decodeAlphaColorMapData.
    ll2_cmap = tag(36, struct.pack("<H", 607) + b"\x03" + struct.pack("<HH", 4, 1)
                   + b"\x00" + zlib.compress(b"\x00" * 8))
    # DefineVideoStream / VideoFrame
    video = tag(60, struct.pack("<HHHH", 606, 1, 4, 4) + b"\x00" + b"\x00")
    vframe = tag(61, struct.pack("<HH", 606, 1) + b"\x00" * 4)
    return swf(bits1 + jpeg_tables + jpeg2 + jpeg3 + lossless + lossless2 + ll2_cmap
               + video + vframe + end())


def build_place() -> bytes:
    # define a character at id 1 so place/remove/grid references resolve
    shape = tag(2, struct.pack("<H", 1) + rect(0, 0, 10, 10)
                + fill_styles([]) + line_styles([]) + shape_records() + zpad())
    # PlaceObject (v1)
    p1 = tag(4, struct.pack("<H", 1) + struct.pack("<H", 1) + matrix())
    # PlaceObject2 with clip actions
    clip = (b"\x00\x00" + struct.pack("<I", 1) + struct.pack("<I", 1)
            + struct.pack("<I", 2) + b"\x04\x00" + struct.pack("<I", 0))
    p2_body = b"\x80" + struct.pack("<H", 2) + clip
    p2 = tag(26, p2_body)
    # PlaceObject3 with a filter list of all eight filter kinds + blend mode.
    filt = bytearray([8])
    filt += b"\x00" + b"\x00" * 23          # DropShadow
    filt += b"\x01" + b"\x00" * 9           # Blur
    filt += b"\x02" + b"\x00" * 15          # Glow
    filt += b"\x03" + b"\x00" * 27          # Bevel
    filt += b"\x04" + b"\x01" + b"\x00" * 4 + b"\x00" + b"\x00" * 19  # GradientGlow
    filt += b"\x05" + b"\x01\x01" + b"\x00" * 12 + b"\x00" * 4 + b"\x00"  # Convolution
    filt += b"\x06" + b"\x00" * 80          # ColorMatrix
    filt += b"\x07" + b"\x01" + b"\x00" * 4 + b"\x00" + b"\x00" * 19  # GradientBevel
    p3_body = b"\x00" + b"\x03" + struct.pack("<H", 3) + bytes(filt) + b"\x01"
    p3 = tag(70, p3_body)
    rem1 = tag(5, struct.pack("<HH", 1, 1))
    rem2 = tag(28, struct.pack("<H", 1))
    tab = tag(66, struct.pack("<H", 0))
    scale = tag(78, struct.pack("<H", 1) + struct.pack("<IIII", 0, 0, 10, 10))
    return swf(shape + p1 + p2 + p3 + rem1 + rem2 + tab + scale + end())


def build_misc() -> bytes:
    # a sprite so DoInitAction has a target; include an action inside it
    inner = do_action() + end()
    sprite = tag(39, struct.pack("<HH", 701, 1) + inner)
    init = tag(59, struct.pack("<H", 701) + b"\x04\x00")
    product = tag(41, struct.pack("<iiHHI", 0, 0, 4, 16, 20171115) + b"\x00" * 8 + zpad(8))
    meta = tag(77, string("<rdf/>"))
    bg = tag(9, b"\xff\x00\x00")
    frame_label = tag(43, string("start") + b"\x00")
    exports = tag(56, struct.pack("<H", 1) + struct.pack("<H", 701) + string("S"))
    imports = tag(57, string("u.swf") + struct.pack("<H", 1)
                  + struct.pack("<H", 711) + string("I"))
    imports2 = tag(71, string("u.swf") + b"\x00\x00"
                   + struct.pack("<H", 1) + struct.pack("<H", 712) + string("J"))
    debugid = tag(63, b"\x00" * 4)
    limits = tag(65, struct.pack("<HH", 100, 100))
    attrs = tag(69, b"\x00" * 4)  # 32 reserved/flag bits
    telemetry = tag(93, b"\x00\x00")  # 16 reserved bits
    scene = tag(86, b"\x00" * 8)
    bindata = tag(87, struct.pack("<H", 702) + struct.pack("<I", 0) + b"\x00" * 4)
    symclass = tag(76, struct.pack("<H", 1) + struct.pack("<H", 701) + string("C"))
    protect = tag(24, b"\x00")
    dbg = tag(58, string("pw"))
    dbg2 = tag(64, b"\x00\x00" + string("pw"))
    abc = tag(72, b"\x00" * 8)
    abc2 = tag(82, b"\x00\x00" + string("a") + b"\x00" * 8)
    unknown = tag(250, b"\x00" * 4)
    return swf(product + meta + bg + frame_label + sprite + init + exports
               + imports + imports2 + debugid + limits + attrs + telemetry + scene
               + bindata + symclass + protect + dbg + dbg2 + abc + abc2
               + unknown + do_action() + tag(1) + end())


def build_action_opcodes() -> bytes:
    # dedicated stream so every ActionDecoder.decode* opcode method is entered
    # through the real DoAction -> decodeDoAction path
    return swf(do_action() + sprite(801, action_stream()) + end())


def sprite(char_id: int, actions: bytes) -> bytes:
    inner = tag(12, actions) + end()
    return tag(39, struct.pack("<HH", char_id, 1) + inner)


BUILDERS = {
    "swftag2-shapes.swf": build_shapes,
    "swftag2-fonts.swf": build_fonts,
    "swftag2-text.swf": build_text,
    "swftag2-audio.swf": build_audio,
    "swftag2-buttons.swf": build_buttons,
    "swftag2-media.swf": build_media,
    "swftag2-place.swf": build_place,
    "swftag2-misc.swf": build_misc,
    "swftag2-actions.swf": build_action_opcodes,
}


def main() -> int:
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, build in BUILDERS.items():
        data = build()
        (out / name).write_bytes(data)
        print(name, len(data))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
