"""Deterministic minimal SWFs with rich AS1/AS2 action streams for
flash.swf.MovieMetaData coverage (walkActions/collectActions/doInitAction/
collectSpriteActions). Bodies follow flash.swf.ActionDecoder formats.
Run: python3 gen_actions.py <outdir>
"""
from __future__ import annotations

import pathlib
import struct
import sys


def bits(values):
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


def rect(x0=0, y0=0, x1=320, y1=240):
    n = max(x0.bit_length(), y0.bit_length(), x1.bit_length(), y1.bit_length(), 1)
    return bits([(n, 5), (x0, n), (x1, n), (y0, n), (y1, n)])


def tag(code, body=b""):
    n = len(body)
    header = (code << 6) | (0x3F if n >= 63 else n)
    out = struct.pack("<H", header)
    if n >= 63:
        out += struct.pack("<I", n)
    return out + body


def cstr(s):
    return s.encode() + b"\x00"


def swf(tags, version=8):
    body = rect() + struct.pack("<H", 0x0C00) + struct.pack("<H", 1) + tags
    return b"FWS" + bytes([version]) + struct.pack("<I", len(body) + 8) + body


def act(code):
    return bytes([code])


def act_len(code, body):
    return bytes([code]) + struct.pack("<H", len(body)) + body


def push_str(s):
    payload = b"\x00" + cstr(s)
    return act_len(0x96, payload)


def push_int(v):
    return act_len(0x96, b"\x07" + struct.pack("<i", v))


def push_const8(i):
    return act_len(0x96, b"\x08" + bytes([i]))


def push_const16(i):
    return act_len(0x96, b"\x09" + struct.pack("<H", i))


def push_float(f):
    return act_len(0x96, b"\x01" + struct.pack("<f", f))


def push_double(d):
    raw = struct.pack("<d", d)
    hi = struct.unpack("<I", raw[4:8])[0]
    lo = struct.unpack("<I", raw[0:4])[0]
    return act_len(0x96, b"\x06" + struct.pack("<I", hi) + struct.pack("<I", lo))


def push_bool(b):
    return act_len(0x96, b"\x05" + bytes([1 if b else 0]))


def push_null():
    return act_len(0x96, b"\x02")


def push_undef():
    return act_len(0x96, b"\x03")


def push_reg(r):
    return act_len(0x96, b"\x04" + bytes([r]))


def const_pool(names):
    body = struct.pack("<H", len(names)) + b"".join(cstr(n) for n in names)
    return act_len(0x88, body)


def rich_actions():
    a = b""
    a += const_pool(["MyClass", "methodName", "var1", "Object", "registerClass", "profile"])
    # push variants
    a += push_str("hello") + push_int(7) + push_const8(0) + push_const16(1)
    a += push_float(1.5) + push_double(2.5) + push_bool(True) + push_null() + push_undef() + push_reg(3)
    a += act(0x4C)  # PushDuplicate
    a += act(0x87) if False else act_len(0x87, b"\x05")  # StoreRegister 5
    # binary pop-1 group (push 2 before)
    for code in (0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x13, 0x21, 0x29, 0x31, 0x22):
        a += push_int(3) + push_int(4) + act(code)
    # unary noop group
    for code in (0x12, 0x14, 0x18, 0x32, 0x33, 0x36, 0x37, 0x30, 0x34):
        a += push_str("x") + act(code)
    # string extract pop2
    a += push_str("abcdef") + push_int(1) + push_int(2) + act(0x15)
    a += push_str("abcdef") + push_int(1) + push_int(2) + act(0x35)
    # variable ops
    a += push_str("var1") + act(0x1C)          # GetVariable (miss -> push key)
    a += push_int(99) + push_str("var1") + act(0x1D)  # SetVariable
    a += push_str("var1") + act(0x1C)          # GetVariable (hit)
    a += push_str("newvar") + push_int(5) + act(0x3C)  # DefineLocal
    a += push_str("local2") + act(0x41)        # DefineLocal2
    a += push_str("var1") + act(0x3A)          # Delete
    a += push_str("var1") + act(0x3B)          # Delete2
    # member ops
    a += push_int(0) + push_int(1) + act(0x4E)  # GetMember via pool indices
    a += push_str("obj") + push_str("member") + push_int(3) + act(0x4F)  # SetMember
    a += push_int(1) + act(0x50) + act(0x51)    # Increment/Decrement
    # call-like, numeric counts
    a += push_int(11) + push_int(2) + push_str("fn") + act(0x3D)      # CallFunction
    a += push_int(0) + push_str("profile") + act(0x3D)                 # CallFunction profile path
    a += push_int(21) + push_int(1) + push_str("Ctor") + act(0x40)      # NewObject
    a += push_int(1) + push_int(2) + push_int(2) + act(0x42)            # InitArray n=2
    a += push_str("k") + push_int(9) + push_int(1) + act(0x43)          # InitObject n=1
    a += push_int(7) + push_str("m") + push_int(8) + act(0x52)          # CallMethod numeric obj2
    a += push_str("2") + push_str("m") + push_int(8) + act(0x52)        # CallMethod string obj2
    a += push_str("notanumber") + push_str("m") + push_int(8) + act(0x52)  # CallMethod bad string -> n=1
    a += push_int(3) + push_str("Cls") + push_str("meth") + act(0x53)   # NewMethod
    # pop-1 Misc
    a += push_int(1) + act(0x17)   # Pop
    a += push_str("lbl") + act(0x9E) if False else push_str("lbl") + bytes([0x9E]) + struct.pack("<H", 0)  # Call
    a += push_str("/url") + push_str("_blank") + act_len(0x9A, b"\x01")  # GetURL2 pop2
    a += push_str("frameLabel") + act_len(0x9F, b"\x01")                 # GotoFrame2 pop
    a += push_str("target1") + act(0x20)                                 # SetTarget2 pop
    a += push_int(1) + act(0x25)                                         # RemoveSprite pop
    a += push_str("f") + act_len(0x8D, b"\x00")                          # WaitForFrame2 pop
    a += push_str("msg") + act(0x26)                                     # Trace pop
    a += act_len(0x99, struct.pack("<h", 0))                             # Jump
    a += push_bool(True) + act_len(0x9D, struct.pack("<h", 0))           # If pop
    a += act_len(0x81, struct.pack("<H", 3))                             # GotoFrame
    a += act_len(0x83, cstr("http://x") + cstr("_self"))                 # GetURL
    a += act_len(0x8B, cstr("target2"))                                  # SetTarget
    a += act_len(0x8C, cstr("label1"))                                   # GotoLabel
    a += act_len(0x8A, struct.pack("<H", 2) + b"\x00")                   # WaitForFrame
    a += act(0x04) + act(0x05) + act(0x06) + act(0x07) + act(0x08) + act(0x09)  # frame controls
    a += act_len(0x89, b"\x01")                                          # StrictMode
    a += bytes([0xAA]) + struct.pack("<H", 2) + b"qt"                    # QuickTime unknown
    a += act(0x77)                                                       # Nop
    # property/sprite ops pop3
    a += push_int(1) + push_str("prop") + push_int(2) + act(0x23)        # SetProperty
    a += push_int(1) + push_int(2) + push_int(3) + act(0x24)             # CloneSprite
    # StartDrag: nonzero third pop -> 4 extra pops; then zero variant
    a += push_int(0) * 4 + push_int(1) + push_int(0) + push_int(0) + act(0x27)
    a += push_int(0) + push_int(0) + push_int(0) + act(0x27)
    a += act(0x28)                                                       # EndDrag
    # type ops noop group
    for code in (0x44, 0x45, 0x46, 0x4A, 0x4B):
        a += push_str("o") + act(code)
    a += push_str("o") + act(0x55)                                       # Enumerate2 noop
    a += push_int(1) + act(0x50)                                         # Increment again
    # Add2/Less2/Equals2/Delete2 already; pushdup/swap
    a += push_int(1) + push_int(2) + act(0x47)
    a += push_int(1) + push_int(2) + act(0x48)
    a += push_int(1) + push_int(2) + act(0x49)
    a += push_int(1) + push_int(2) + act(0x4D)                           # StackSwap
    # bit ops
    a += push_int(1) + push_int(2) + act(0x60)
    a += push_int(1) + push_int(2) + act(0x61)
    a += push_int(1) + push_int(2) + act(0x63)
    a += push_int(1) + push_int(2) + act(0x62)
    a += push_int(1) + push_int(2) + act(0x64)
    a += push_int(1) + push_int(2) + act(0x65)
    a += push_int(1) + push_int(2) + act(0x3F)                           # Modulo noop
    a += push_int(1) + push_int(2) + act(0x54)                           # InstanceOf pop
    a += push_int(1) + push_int(2) + act(0x66)                           # StrictEquals pop
    a += push_int(1) + push_int(2) + act(0x67)                           # Greater pop
    a += push_int(1) + push_int(2) + act(0x68)                           # StringGreater pop
    a += push_str("err") + act(0x2A)                                     # Throw pop
    a += push_int(1) + act(0x3E)                                         # Return pop
    a += push_str("Base") + push_str("Sub") + push_str("ctor") + act(0x69)  # Extends
    a += push_str("o") + act(0x2B)                                       # CastOp
    a += push_str("o") + act(0x2C)                                       # ImplementsOp
    # DefineFunction (named, non-empty body) + DefineFunction2 (params/registers)
    fnbody = push_int(1) + act(0x3E) + b"\x00"
    dfhead = cstr("myFunc") + struct.pack("<H", 2) + cstr("a") + cstr("b") + struct.pack("<H", len(fnbody))
    a += act_len(0x9B, dfhead) + fnbody
    df2head = (cstr("myFunc2") + struct.pack("<H", 2) + bytes([4]) + struct.pack("<H", 0x41)
               + b"\x01" + cstr("p1") + b"\x02" + cstr("p2")
               + struct.pack("<H", len(fnbody)))
    a += act_len(0x8E, df2head) + fnbody
    # anonymous DefineFunction (empty name, empty body) after dummy on stack
    a += push_int(0) + push_str("profile") + act(0x3D)  # leaves dummy
    dfempty = cstr("") + struct.pack("<H", 0) + struct.pack("<H", 0)
    a += act_len(0x9B, dfempty)
    # With
    withbody = push_str("x") + act(0x1C)  # no end byte: decoder reads With body in-stream
    a += push_str("obj") + bytes([0x94]) + struct.pack("<H", 2) + struct.pack("<H", len(withbody)) + withbody
    # Try/catch/finally (by name)
    tryblock = push_int(1) + act(0x26)
    catchblock = push_str("caught") + act(0x26)
    finblock = push_str("fin") + act(0x26)
    trybody = (bytes([0x03]) + struct.pack("<H", len(tryblock)) + struct.pack("<H", len(catchblock))
               + struct.pack("<H", len(finblock)) + cstr("err"))
    a += act_len(0x8F, trybody) + tryblock + catchblock + finblock
    a += b"\x00"
    return a


def register_class_actions():
    a = b""
    a += push_str("MyClass") + act(0x1C)
    a += push_str("MyClassLinkage") + push_int(2)
    a += push_str("Object") + act(0x1C)
    a += push_str("registerClass") + act(0x52) + act(0x17)
    a += b"\x00"
    return a


def export(name, char_id):
    return tag(56, struct.pack("<HH", 1, char_id) + cstr(name))


def sprite(char_id, inner_tags):
    return tag(39, struct.pack("<HH", char_id, 1) + inner_tags + tag(0))


def build_actions1():
    return swf(tag(12, rich_actions()) + tag(1) + tag(0), version=8)


def build_actions2():
    # sprite 5 exported as __Packages.MyClass; DoInitAction registerClass pattern;
    # DefineFunction naming under className; nested sprite + DefineButton(7).
    init = register_class_actions()
    named = b""
    named += push_str("MyClass") + act(0x1C)  # stack: MyClass (non-dummy)
    fnbody = push_int(1) + act(0x3E) + b"\x00"
    dfhead = cstr("") + struct.pack("<H", 0) + struct.pack("<H", len(fnbody))
    named += act_len(0x9B, dfhead) + fnbody  # anonymous -> name from stack "MyClass" -> endsWith -> [constructor] naming
    named += b"\x00"
    # NOTE: tag 7 (DefineButton) is omitted: TagDecoder.decodeDefineButton
    # dereferences condActions[0] before initializing it (NPE), so no
    # conforming input reaches MovieMetaData.defineButton for tag 7.
    inner = tag(12, named) + tag(0)
    return swf(
        sprite(5, tag(0))
        + tag(59, struct.pack("<H", 5) + init)
        + sprite(6, inner)
        + export("__Packages.MyClass", 5)
        + tag(1) + tag(0),
        version=8,
    )


def build_actions3():
    # version 5: DefineButton2 (34) with one cond action + PlaceObject2 clip actions
    cond_actions = push_str("over") + act(0x26) + b"\x00"
    # record: u16 nextOffset(=2+2+len) cond(2 bytes) actions ; last: cond + actions
    rec1 = struct.pack("<H", 4 + len(cond_actions)) + b"\x00\x01" + cond_actions
    last = b"\x02\x00" + cond_actions
    button2_body = struct.pack("<H", 11) + b"\x00" + struct.pack("<H", 1) + b"\x00" + rec1 + struct.pack("<H", 0) + last
    clip_actions = push_str("clipped") + act(0x26) + b"\x00"
    clip = (struct.pack("<H", 0) + struct.pack("<I", 0x0001)
            + struct.pack("<I", 0x0001) + struct.pack("<I", len(clip_actions)) + clip_actions
            + struct.pack("<I", 0))
    place = tag(26, bytes([0x80]) + struct.pack("<H", 1) + clip)
    return swf(tag(34, button2_body) + place + tag(1) + tag(0), version=8)


def main():
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    (out / "actions1.swf").write_bytes(build_actions1())
    (out / "actions2.swf").write_bytes(build_actions2())
    (out / "actions3.swf").write_bytes(build_actions3())
    print("wrote", sorted(p.name for p in out.glob("*.swf")))


if __name__ == "__main__":
    main()
