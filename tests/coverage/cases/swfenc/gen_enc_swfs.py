"""Deterministic SWF inputs that drive TagEncoder/ActionEncoder re-encoding.

# /// script
# requires-python = ">=3.11"
# ///
Writes two uncompressed FWS inputs:

* ``actions-rich.swf`` — a root DoAction carrying the high-bit AS2 opcodes
  (Push of every constant type, branches with forward patching, With, Try,
  DefineFunction/2, ConstantPool, GetURL/2, GotoFrame/2, WaitForFrame/2,
  StoreRegister, StrictMode, unknown).  Java's decode -> encode path reaches
  ``ActionEncoder.encode``/``encodePush``/``patchForwardBranches``/etc.
* ``tags-fonttext.swf`` — DefineFont2 (with layout + kerning), DefineFont1,
  DefineFontInfo, DefineText (with a text record) and DefineEditText.  The
  same decode -> encode path reaches the corresponding ``TagEncoder`` methods.

The files are generated for the reference Java tools; they are coverage
inputs only.  No fingerprints, masks, divergence tables or corpus files are
touched.  Regenerate with ``python3 gen_enc_swfs.py <out-dir>``.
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


def end() -> bytes:
    return tag(0)


def s(value: str) -> bytes:
    return value.encode() + b"\x00"


def lstr(value: str) -> bytes:
    b = value.encode()
    return u8(len(b)) + b


def u8(v: int) -> bytes:
    return bytes([v & 0xFF])


def u16(v: int) -> bytes:
    return struct.pack("<H", v & 0xFFFF)


def si16(v: int) -> bytes:
    return struct.pack("<h", v)


def u32(v: int) -> bytes:
    return struct.pack("<I", v & 0xFFFFFFFF)


def swf(tags: bytes, version: int = 8) -> bytes:
    body = rect() + u16(0x0C00) + u16(1) + tags
    return b"FWS" + bytes([version]) + struct.pack("<I", len(body) + 8) + body


# ---- AS2 action builders (opcode >= 0x80, length prefix included) ----
def wl(op: int, payload: bytes) -> bytes:
    return u8(op) + u16(len(payload)) + payload


def push(*pairs: tuple[int, bytes]) -> bytes:
    return wl(0x96, b"".join(u8(t) + v for t, v in pairs))


def goto_frame(frame: int) -> bytes:
    return wl(0x81, u16(frame))


def get_url(url: str, target: str = "") -> bytes:
    return wl(0x83, s(url) + s(target))


def wait_for_frame(frame: int, skip: int) -> bytes:
    return wl(0x8A, u16(frame) + u8(skip))


def set_target(name: str) -> bytes:
    return wl(0x8B, s(name))


def goto_label(name: str) -> bytes:
    return wl(0x8C, s(name))


def wait_for_frame2(skip: int) -> bytes:
    return wl(0x8D, u8(skip))


def constant_pool(*strings: str) -> bytes:
    return wl(0x88, u16(len(strings)) + b"".join(s(x) for x in strings))


def strict_mode(on: int) -> bytes:
    return wl(0x89, u8(on))


def store_register(reg: int) -> bytes:
    return wl(0x87, u8(reg))


def get_url2(method: int) -> bytes:
    return wl(0x9A, u8(method))


def goto_frame2(flags: int) -> bytes:
    return wl(0x9F, u8(flags))


def unknown(op: int, data: bytes) -> bytes:
    return wl(op, data)


def branch(op: int, offset: int) -> bytes:
    return wl(op, si16(offset))


def define_function(name: str, params: list[str], code: bytes) -> bytes:
    # length covers only the header; nested code bytes follow the record
    header = s(name) + u16(len(params)) + b"".join(s(p) for p in params) + u16(len(code))
    return u8(0x9B) + u16(len(header)) + header + code


def define_function2(name: str, params: list[str], regs: list[int], flags: int,
                     regcount: int, code: bytes) -> bytes:
    header = s(name) + u16(len(params)) + u8(regcount) + u16(flags)
    header += b"".join(u8(r) + s(p) for r, p in zip(regs, params)) + u16(len(code))
    return u8(0x8E) + u16(len(header)) + header + code


def with_action(size: int) -> bytes:
    return wl(0x94, u16(size))


def try_action(flags: int, trysize: int, catchsize: int, finallysize: int,
               catchname: bytes = b"x\x00") -> bytes:
    payload = u8(flags) + u16(trysize) + u16(catchsize) + u16(finallysize) + catchname
    return wl(0x8F, payload)


def low(*codes: int) -> bytes:
    return b"".join(u8(c) for c in codes)


def build_actions() -> bytes:
    # Forward Jump at offset 0 to the end of the action stream; patched after
    # the total length is known so the decoder registers a label at EOF.
    jmp = branch(0x99, 0)
    parts = [jmp]
    parts.append(constant_pool("a", "b", "c"))
    parts += [
        goto_frame(1), get_url("http://x", "_blank"), wait_for_frame(1, 0),
        set_target("/x"), goto_label("frame1"), wait_for_frame2(0),
        strict_mode(1), store_register(2), get_url2(1), goto_frame2(1),
        unknown(0x9C, b"\x01\x02\x03\x04"), u8(0x9E) + u16(0),  # Call (bug: no length)
        low(0x04, 0x0A, 0x0B, 0x0C, 0x26, 0x17),
        push((0, s("hello")), (1, struct.pack("<f", 1.5)), (2, b""), (3, b""),
             (4, u8(1)), (5, u8(1)), (6, struct.pack("<d", 2.25)), (7, u32(42)),
             (8, u8(0)), (9, u16(1))),
        define_function("f", ["a", "b"], low(0x0A, 0x26, 0x00)),
        define_function2("g", ["x"], [1], 0x0001, 1, low(0x0B, 0x00)),
        with_action(4), low(0x04, 0x04),
        try_action(0x01, 2, 2, 0, s("e")), low(0x04, 0x04, 0x04, 0x04),
        branch(0x9D, -4), low(0x00),
    ]
    body = b"".join(parts)
    off = len(body) - (0 + 5)  # label at EOF; reader offset after SI16 is +5
    patched = si16(off)
    body = jmp[:3] + patched + body[len(jmp):]
    return swf(tag(12, body) + tag(1) + end())


# ---- font/text tag bodies ----
def matrix_scale() -> bytes:
    return bits([(1, 1), (1, 5), (1, 1), (1, 1), (0, 1), (1, 5), (0, 1), (0, 1)])


def font2(tag_id: int = 1) -> bytes:
    flags = bits([(1, 1), (0, 1), (0, 1), (1, 1), (0, 1), (1, 1), (0, 1), (0, 1)])
    body = (u16(tag_id) + flags + u8(0) + lstr("Test") + u16(1) + u16(0) + u16(1)
            + b"\x00" + u16(65) + u16(800) + u16(0xfff8) + u16(0) + u16(500)
            + rect(0, 0, 0, 0) + u16(1) + u16(65) + u16(66) + u16(1))
    return tag(48, body)  # stagDefineFont2


def build_fonttext() -> bytes:
    font1 = tag(10, u16(2) + u16(1) + u16(0) + u16(1) + b"\x00" + u8(65))
    finfo = u16(2) + lstr("Serif") + bits([(0, 3), (0, 1), (1, 1), (0, 1), (0, 1), (1, 1)]) + u16(65)
    tf = (1 << 7) | (1 << 2) | (1 << 3)  # hasFont | hasColor | hasHeight
    tr = u8(tf) + u16(1) + bytes([0, 0, 0]) + u16(12) + u8(1) + bits([(0, 4), (0, 4)])
    dtext = u16(3) + rect(0, 0, 100, 20) + matrix_scale() + u8(4) + u8(4) + tr + u8(0)
    order = ["hasText", "wordWrap", "multiline", "password", "readOnly", "hasTextColor",
             "hasMaxLength", "hasFont", "hasFontClass", "autoSize", "hasLayout", "noSelect",
             "border", "wasStatic", "html", "useOutlines"]
    selected = {"hasText", "hasTextColor", "hasMaxLength", "hasFont", "hasLayout"}
    eb = bits([(1 if name in selected else 0, 1) for name in order])
    edit = (u16(4) + rect(0, 0, 80, 20) + eb + u16(1) + u16(12) + bytes([0, 0, 0, 255])
            + u16(10) + u8(0) + u16(0) * 4 + lstr("var") + lstr("hi"))
    return swf(font2() + font1 + tag(13, finfo) + tag(11, dtext) + tag(37, edit) + tag(1) + end())


def main() -> int:
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, data in {"actions-rich.swf": build_actions(),
                       "tags-fonttext.swf": build_fonttext()}.items():
        (out / name).write_bytes(data)
        print(name, len(data))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
