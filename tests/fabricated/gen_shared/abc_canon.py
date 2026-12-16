"""Canonical ABC encoding: instruction decode, keyed bodies/traits, and
the iterative method/class key computation. See abc_canon_parse.py for
the parsing half and the design overview."""

from __future__ import annotations

import bisect
import hashlib
import struct
import zlib

from abc_canon_parse import (Abc, CanonError, Enc, NotSwfError, OP_SPEC,
                             ROUNDS, Reader, _oob, _sha)

def _branch(e: Enc, pc: int, starts: list, code_len: int) -> None:
    idx = bisect.bisect_left(starts, pc)
    if idx < len(starts) and starts[idx] == pc:
        e.t(0x62); e.i64(idx)
    elif pc == code_len:
        e.t(0x62); e.i64(len(starts))
    else:
        e.t(0x42); e.i64(pc)


def _decode(code: bytes, abc: Abc):
    r = Reader(code)
    instrs, starts = [], []
    while r.p < len(code):
        pc = r.p
        op = r.u8()
        spec = OP_SPEC[op]
        form, dom = spec >> 4, spec & 0x0F
        if form == 0:
            raise CanonError(f"unknown opcode 0x{op:02x} at {pc}")
        starts.append(pc)
        ops: list = []
        if form == 1:
            pass
        elif form == 2:
            ops.append(("y", r.u8()))
        elif form == 3:
            ops.append(_u30_op(r, dom, abc))
        elif form == 4:
            ops.append(_u30_op(r, dom, abc)); ops.append(("u", r.u30()))
        elif form == 5:
            ops.append(("b", r.p + 3 + r.s24()))
        elif form == 6:
            default = pc + r.s24()
            cases = [pc + r.s24() for _ in range(r.u30() + 1)]
            ops.append(("w", default, cases))
        elif form == 7:
            kind = r.u8(); sidx = r.u30(); slot = r.u8(); line = r.u30()
            ops.append(("d", kind, abc.key_string(sidx), slot, line))
        instrs.append((op, ops))
    return instrs, starts


def _u30_op(r: Reader, dom: int, abc: Abc):
    v = r.u30()
    if dom == 0:
        return ("u", v)
    if dom == 8:
        return ("m", v)
    if dom == 9:
        return ("c", v)
    if dom == 10:
        return ("e", v)
    key = {1: abc.key_string, 2: abc.key_int, 3: abc.key_uint, 4: abc.key_double,
           5: abc.key_decimal, 6: abc.key_ns, 7: abc.key_mn}[dom](v)
    return ("p", key)


def _resolve(keys, idx: int, placeholder: bytes, tag: bytes) -> bytes:
    if keys is None:
        return placeholder
    if idx < len(keys):
        return keys[idx]
    return _oob(tag, idx)


def _exc_key(abc: Abc, exc, starts, code_len) -> bytes:
    e = Enc()
    e.t(0x58)
    for pc in exc[:3]:
        _branch(e, pc, starts, code_len)
    e.bs(abc.key_mn(exc[3]))
    e.bs(abc.key_mn(exc[4]))
    return e.done()


class Canon:
    def __init__(self, abc: Abc) -> None:
        self.abc = abc
        self.md_keys = abc.metadata_keys()
        self.sigs = [abc.sig_enc(m) for m in abc.methods]
        self.bodies = []
        for raw in abc.bodies:
            instrs, starts = _decode(raw["code"], abc)
            body = {k: raw[k] for k in ("method", "max_stack", "locals",
                                        "init_scope", "max_scope", "traits")}
            body["code_len"] = len(raw["code"])
            body["instrs"], body["starts"] = instrs, starts
            body["exc_keys"] = [_exc_key(abc, e, starts, len(raw["code"]))
                                for e in raw["excs"]]
            self.bodies.append(body)
        self.by_method: dict = {}
        for body in self.bodies:
            self.by_method.setdefault(body["method"], []).append(body)

    def trait_key(self, t, mkeys, ckeys) -> bytes:
        abc = self.abc
        name, attr, a, b, val, md = t
        e = Enc(); e.t(0x54); e.bs(abc.key_mn(name)); e.u8(attr)
        kind = attr & 0x0F
        if kind in (0, 6):
            e.u64(a); e.bs(abc.key_mn(b))
            if val is None:
                e.t(0x30)
            else:
                e.t(0x31); e.u8(val[1]); e.bs(abc.value_key(val[1], val[0]))
        elif kind in (1, 2, 3, 5):
            e.u64(a); e.bs(_resolve(mkeys, b, b"@m", b"m"))
        elif kind == 4:
            e.u64(a); e.bs(_resolve(ckeys, b, b"@c", b"c"))
        e.u64(len(md))
        for idx in md:
            e.bs(abc.key_metadata(idx, self.md_keys))
        return e.done()

    def trait_list(self, traits, mkeys, ckeys) -> bytes:
        e = Enc()
        keys = sorted(self.trait_key(t, mkeys, ckeys) for t in traits)
        e.u64(len(keys))
        for k in keys:
            e.bs(k)
        return e.done()

    def body_enc(self, body, mkeys, ckeys) -> bytes:
        e = Enc(); e.t(0x42)
        e.u64(body["max_stack"]); e.u64(body["locals"])
        e.u64(body["init_scope"]); e.u64(body["max_scope"])
        e.u64(len(body["instrs"]))
        for op, ops in body["instrs"]:
            e.u8(op)
            for o in ops:
                tag = o[0]
                if tag == "u":
                    e.t(0x75); e.u64(o[1])
                elif tag == "y":
                    e.t(0x79); e.u8(o[1])
                elif tag == "p":
                    e.t(0x70); e.bs(o[1])
                elif tag == "m":
                    e.t(0x6D); e.bs(_resolve(mkeys, o[1], b"@m", b"m"))
                elif tag == "c":
                    e.t(0x63); e.bs(_resolve(ckeys, o[1], b"@c", b"c"))
                elif tag == "e":
                    e.t(0x65)
                    e.bs(body["exc_keys"][o[1]] if o[1] < len(body["exc_keys"])
                         else _oob(b"e", o[1]))
                elif tag == "b":
                    _branch(e, o[1], body["starts"], body["code_len"])
                elif tag == "w":
                    e.t(0x77); _branch(e, o[1], body["starts"], body["code_len"])
                    e.u64(len(o[2]))
                    for pc in o[2]:
                        _branch(e, pc, body["starts"], body["code_len"])
                elif tag == "d":
                    e.t(0x64); e.u8(o[1]); e.bs(o[2]); e.u8(o[3]); e.u64(o[4])
        e.u64(len(body["exc_keys"]))
        for k in sorted(body["exc_keys"]):
            e.bs(k)
        e.b += self.trait_list(body["traits"], mkeys, ckeys)
        return e.done()

    def method_key(self, idx: int, mkeys, ckeys) -> bytes:
        e = Enc(); e.t(0x57); e.bs(self.sigs[idx])
        bodies = self.by_method.get(idx, [])
        e.u64(len(bodies))
        for k in sorted(self.body_enc(b, mkeys, ckeys) for b in bodies):
            e.bs(k)
        return _sha(e.done())

    def class_pair_key(self, i: int, mkeys, ckeys) -> bytes:
        abc = self.abc
        e = Enc(); e.t(0x4B)
        if i < len(abc.instances):
            name, sup, flags, prot, ifaces, iinit, traits = abc.instances[i]
            x = Enc(); x.t(0x49); x.bs(abc.key_mn(name)); x.bs(abc.key_mn(sup))
            x.u8(flags); x.u64(1 if prot is not None else 0)
            if prot is not None:
                x.bs(abc.key_ns(prot))
            x.u64(len(ifaces))
            for f in ifaces:
                x.bs(abc.key_mn(f))
            x.bs(_resolve(mkeys, iinit, b"@m", b"m"))
            x.b += self.trait_list(traits, mkeys, ckeys)
            e.bs(x.done())
        else:
            e.bs(b"")
        if i < len(abc.classes):
            cinit, traits = abc.classes[i]
            x = Enc(); x.t(0x43); x.bs(_resolve(mkeys, cinit, b"@m", b"m"))
            x.b += self.trait_list(traits, mkeys, ckeys)
            e.bs(x.done())
        else:
            e.bs(b"")
        return _sha(e.done())

    def script_key(self, s, mkeys, ckeys) -> bytes:
        e = Enc(); e.t(0x52); e.bs(_resolve(mkeys, s[0], b"@m", b"m"))
        e.b += self.trait_list(s[1], mkeys, ckeys)
        return _sha(e.done())

    def hash(self, flags: int, name: bytes) -> str:
        abc = self.abc
        mkeys = ckeys = None
        npairs = max(len(abc.instances), len(abc.classes))
        for _ in range(ROUNDS):
            new_m = [self.method_key(i, mkeys, ckeys) for i in range(len(abc.methods))]
            new_c = [self.class_pair_key(i, mkeys, ckeys) for i in range(npairs)]
            mkeys, ckeys = new_m, new_c
        e = Enc(); e.t(0x41); e.bs(name); e.u64(flags)
        e.u64(abc.minor); e.u64(abc.major)
        pools = [
            [abc.key_int(i) for i in range(1, len(abc.ints))],
            [abc.key_uint(i) for i in range(1, len(abc.uints))],
            [abc.key_double(i) for i in range(1, len(abc.doubles))],
            [abc.key_decimal(i) for i in range(1, len(abc.decimals))],
            [abc.key_string(i) for i in range(1, len(abc.strings))],
            [abc.key_ns(i) for i in range(1, len(abc.namespaces))],
            [abc.key_nsset(i) for i in range(1, len(abc.nssets))],
            [abc.key_mn(i) for i in range(1, len(abc.multinames))],
        ]
        for keys in pools:
            e.u64(len(keys))
            for k in sorted(keys):
                e.bs(k)
        e.u64(len(self.md_keys))
        for k in sorted(self.md_keys):
            e.bs(k)
        e.u64(len(mkeys))
        for k in sorted(mkeys):
            e.bs(k)
        e.u64(len(ckeys))
        for k in sorted(ckeys):
            e.bs(k)
        scripts = [self.script_key(s, mkeys, ckeys) for s in abc.scripts]
        e.u64(len(scripts))
        for k in sorted(scripts):
            e.bs(k)
        orphans = [self.body_enc(b, mkeys, ckeys) for b in self.bodies
                   if b["method"] >= len(abc.methods)]
        e.u64(len(orphans))
        for k in sorted(orphans):
            e.bs(k)
        return hashlib.sha256(e.done()).hexdigest()



def abc_sha256(data: bytes) -> str:
    return Canon(Abc(data)).hash(0, b"")


def doabc_sha256(payload: bytes) -> str:
    if len(payload) < 4:
        raise CanonError("DoABC payload too short")
    flags = struct.unpack("<I", payload[:4])[0]
    nul = payload.find(b"\x00", 4)
    if nul < 0:
        raise CanonError("DoABC name unterminated")
    return Canon(Abc(payload[nul + 1:])).hash(flags, payload[4:nul])


def swf_doabc_sha256(data: bytes) -> list:
    if len(data) < 8 or data[:3] not in (b"CWS", b"FWS"):
        raise NotSwfError("not a CWS/FWS SWF")
    if data[:3] == b"CWS":
        try:
            body = zlib.decompress(data[8:])
        except zlib.error as exc:
            raise NotSwfError(f"bad zlib: {exc}") from exc
    else:
        body = data[8:]
    if not body:
        raise CanonError("empty SWF body")
    nbits = body[0] >> 3
    pos = (5 + 4 * nbits + 7) // 8 + 4
    out = []
    while pos + 2 <= len(body):
        hdr = struct.unpack("<H", body[pos:pos + 2])[0]
        pos += 2
        code, ln = hdr >> 6, hdr & 0x3F
        if ln == 0x3F:
            if pos + 4 > len(body):
                raise CanonError("truncated tag header")
            ln = struct.unpack("<I", body[pos:pos + 4])[0]
            pos += 4
        if pos + ln > len(body):
            raise CanonError("truncated tag")
        if code == 82:
            out.append(doabc_sha256(body[pos:pos + ln]))
        pos += ln
        if code == 0:
            break
    return out


# Shared synthetic vectors (hex DoABC payloads). The Rust unit tests assert
# the same relations and the same base hash; keep the two in lockstep.
_VECTORS = {
    "base": "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000",
    "perm": "00000000746573740010002e000000000405776f726c640568656c6c6f016d02160201020701020101000103000000010000010001010101042c0229470000",
    "changed": "00000000746573740010002e00000000040568616c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000",
    "opcode": "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c012a470000",
    "stack": "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010002010101042c0129470000",
    "dup": "00000000746573740010002e00000000050568656c6c6f0568656c6c6f05776f726c64016d02160201020701020101000104000000010000010001010101042c0229470000",
}
_EXPECTED_BASE = "a39efca13a2b17edbc6ce3dcc63512fc998874e9fb392d01e0d4725079e11734"


def _self_check() -> None:
    h = {k: doabc_sha256(bytes.fromhex(v)) for k, v in _VECTORS.items()}
    assert h["perm"] == h["base"], (h["perm"], h["base"])
    for k in ("changed", "opcode", "stack", "dup"):
        assert h[k] != h["base"], k
    if _EXPECTED_BASE:
        assert h["base"] == _EXPECTED_BASE, (h["base"], _EXPECTED_BASE)
    # BACKING-NAME-HASH: digit prefix of `_<digits><prop>` masks,
    # property suffix stays sensitive (mirrors the Rust unit test).
    base = bytes.fromhex(_VECTORS["base"])
    at = base.find(b"\x05hello")
    assert at >= 0
    def with_first(s: bytes) -> str:
        return doabc_sha256(base[:at] + bytes([len(s)]) + s + base[at + 6:])
    assert with_first(b"_97hello") == with_first(b"_3826002220hello")
    assert with_first(b"_97hello") != with_first(b"_97world")
    assert with_first(b"_97hello") != with_first(b"_hello")
    assert with_first(b"_97hello") != with_first(b"_0123hello")
    # ABC-DEBUG-PATH (mirrors the Rust unit test): reconstruction dirs
    # mask, plain absolutized source paths mask to the same
    # `<WORKDIR>;;<basename>` token, basenames stay exact, and plain
    # relative / non-source-suffix absolute paths stay exact.
    assert with_first(b"/tmp/aaa;;App.mxml") == with_first(b"/tmp/bbb-x;;App.mxml")
    assert with_first(b"/tmp/aaa/App.mxml") == with_first(b"/tmp/bbb-x/App.mxml")
    assert with_first(b"/tmp/aaa/App.mxml") == with_first(b"/tmp/aaa;;App.mxml")
    assert with_first(b"/tmp/aaa/Widget.AS") == with_first(b"/tmp/bbb/Widget.AS")
    assert with_first(b"C:\\work\\Widget.as") == with_first(b"/tmp/bbb/Widget.as")
    assert with_first(b"/tmp/aaa/Widget.AS") != with_first(b"/tmp/aaa/Widget.as")
    assert with_first(b"/tmp/aaa/App.mxml") != with_first(b"/tmp/aaa/Other.mxml")
    assert with_first(b"/tmp/aaa;pkg;Widget.as") != with_first(b"/tmp/aaa/pkg/Widget.as")
    assert with_first(b"/tmp/aaa/App.txt") != with_first(b"/tmp/bbb/App.txt")
    assert with_first(b"App.mxml") != with_first(b"/tmp/aaa/App.mxml")
    assert with_first(b"pkg/App.mxml") != with_first(b"/tmp/aaa/App.mxml")
    assert with_first(b"pkg/App.mxml") != with_first(b"other/App.mxml")
    print(f"abc_canon self-check ok (base={h['base']})")


if __name__ == "__main__":
    _self_check()
