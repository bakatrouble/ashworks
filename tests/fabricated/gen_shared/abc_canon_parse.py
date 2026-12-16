#!/usr/bin/env python3
"""Canonical ABC content hash for the fabricated corpus (shared bless side).

One implementation of the Tier-A canonicalizer, imported by every area's
fingerprinter. The Rust twin lives in `crates/golden-harness/src/abc_canon.rs`
(+ `abc_canon_encode.rs` / `abc_ops.rs`); both produce byte-identical
canonical encodings. `python3 abc_canon.py` runs the self-check vectors
(also asserted by the Rust unit tests) to guard against drift.

Design: every pool/table index is replaced by a recursive content key
(string = raw bytes; namespace = (kind, string key); multiname from its
components, TypeName recursive; metadata = string-keyed items). Method and
class (instance+class pair) keys are SHA-256 hashes whose inputs embed
neighbor keys; because call/class graphs cycle (a method may call itself),
keys are computed by bounded iterative refinement (WL coloring): round 0
resolves method/class references to typed placeholders, each further round
substitutes the previous round's keys, ROUNDS rounds total. Instruction
immediates keyed likewise: pool operands -> pool keys, newfunction/callstatic
-> method key, newclass/callinterface -> class key, newcatch -> exception
entry key. Branch/lookupswitch/exception targets encode the target
*instruction index*, not the byte displacement (widths shift under pool
renumbering). Everything else (opcodes, raw immediates, max_stack,
locals, scope depths, slot/disp ids, debug operands with keyed strings) is
compared as-is. Constant pools, trait lists, method lists, class pairs,
script lists, exception lists and body lists compare as multisets (sorted
keys, duplicates counted). The final encoding is SHA-256 hex.

Opcode operand shapes follow the reference `macromedia.abc.Decoder` walk;
OP_SPEC packs (form, domain) per opcode byte (see abc_ops.rs).
"""

from __future__ import annotations

import hashlib
import struct

ROUNDS = 8
MN_DEPTH = 32

# forms: 0 invalid, 1 none, 2 u8, 3 u30, 4 u30x2, 5 s24, 6 switch, 7 debug
# domains: 0 raw, 1 string, 2 int, 3 uint, 4 double, 5 decimal, 6 namespace,
# 7 multiname, 8 method, 9 class, 10 exception
OP_SPEC = [
    0x00,0x10,0x10,0x10,0x37,0x37,0x31,0x10,0x30,0x10,0x10,0x10,0x50,0x50,0x50,0x50,
    0x50,0x50,0x50,0x50,0x50,0x50,0x50,0x50,0x50,0x50,0x50,0x60,0x10,0x10,0x10,0x10,
    0x10,0x10,0x30,0x10,0x20,0x30,0x10,0x10,0x10,0x10,0x10,0x10,0x31,0x32,0x33,0x34,
    0x10,0x36,0x40,0x35,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x00,
    0x38,0x30,0x30,0x40,0x48,0x47,0x47,0x10,0x10,0x30,0x47,0x10,0x47,0x39,0x47,0x47,
    0x10,0x10,0x10,0x30,0x30,0x30,0x30,0x10,0x39,0x37,0x3a,0x10,0x00,0x37,0x37,0x37,
    0x37,0x37,0x30,0x30,0x10,0x20,0x37,0x30,0x37,0x10,0x37,0x10,0x30,0x30,0x30,0x30,
    0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x30,0x00,0x00,0x00,0x00,0x00,
    0x37,0x10,0x10,0x10,0x10,0x10,0x37,0x10,0x10,0x10,0x00,0x00,0x00,0x00,0x00,0x30,
    0x10,0x10,0x30,0x10,0x30,0x10,0x10,0x10,0x00,0x00,0x00,0x00,0x30,0x40,0x30,0x40,
    0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,
    0x10,0x10,0x37,0x10,0x10,0x30,0x30,0x30,0x30,0x30,0x00,0x00,0x00,0x00,0x00,0x00,
    0x10,0x10,0x30,0x30,0x10,0x10,0x10,0x10,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x10,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x70,
    0x30,0x31,0x30,0x10,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
]


class CanonError(ValueError):
    """ABC bytes cannot be canonicalized (truncated/invalid/unsupported)."""


class NotSwfError(CanonError):
    """Input is not a parseable SWF (mirrors the Raw/BadZlib tag kinds)."""


def _sha(data: bytes) -> bytes:
    return hashlib.sha256(data).hexdigest().encode()


class Enc:
    __slots__ = ("b",)

    def __init__(self) -> None:
        self.b = bytearray()

    def t(self, tag: int) -> None:
        self.b.append(tag)

    def u8(self, v: int) -> None:
        self.b.append(v & 0xFF)

    def u64(self, v: int) -> None:
        self.b += struct.pack("<Q", v & 0xFFFFFFFFFFFFFFFF)

    def i64(self, v: int) -> None:
        self.b += struct.pack("<q", v)

    def bs(self, data: bytes) -> None:
        self.u64(len(data))
        self.b += data

    def done(self) -> bytes:
        return bytes(self.b)


def _plain_debug_path_split(s: str):
    # Mirror of Rust `parity_mask::plain_debug_path_split`: absolute
    # with >= 2 separators, or cwd-relative `./...` (one leading
    # separator suffices); no empty segments, no `;`/ASCII whitespace
    # or control, no `:` outside a drive prefix; basename non-empty,
    # not `.`-led, ending (ASCII-case-insensitively) in a source suffix.
    if ";" in s:
        return None
    drive = (len(s) >= 3 and s[0].isascii() and s[0].isalpha()
             and s[1] == ":" and s[2] in "/\\")
    dot_rel = s.startswith("./")
    if not drive and not s.startswith("/") and not dot_rel:
        return None
    seps, prev_sep = [], False
    for i, c in enumerate(s):
        if ord(c) <= 0x20 or ord(c) == 0x7F or (c == ":" and not (drive and i == 1)):
            return None
        if c in "/\\":
            if prev_sep:
                return None
            seps.append(i)
        prev_sep = c in "/\\"
    if len(seps) < 2 and not dot_rel:
        return None
    dir_seg, basename = s[:seps[-1]], s[seps[-1] + 1:]
    if not basename or basename.startswith("."):
        return None
    for suf in (".as", ".mxml", ".fxg"):
        tail = "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in basename[-len(suf):])
        if len(basename) > len(suf) and tail == suf:
            return (dir_seg, basename)
    return None


def _normalize_debug_path(raw: bytes) -> bytes:
    # Mirror of Rust `parity_mask::normalize_debug_path_bytes`
    # (ABC-DEBUG-PATH): BytecodeEmitter.java:146-174 reconstruction
    # forms `<dir>;;<file>` / `<dir>;<relative>;<file>`; the directory
    # segment is the workdir slot — absolute as Java reconstructs from
    # the canonical source name (BytecodeEmitter.java:146-174), or the
    # literal "." the port emits for a cwd-relativized DebugFile
    # (FLEX-8 reproducible naming; same semantic slot as Java's absolute
    # cwd) — and is replaced by <WORKDIR>. The suffix (relative
    # segments + basename) is kept verbatim. A plain source path
    # (absolute, or cwd-relative `./...`) becomes
    # `<WORKDIR>;;<basename>`. Anything else (including non-UTF-8)
    # is unchanged.
    try:
        s = raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw
    cut = s.find(";")
    if cut < 0:
        plain = _plain_debug_path_split(s)
        return ("<WORKDIR>;;" + plain[1]).encode("utf-8") if plain else raw
    dir_seg, suffix = s[:cut], s[cut + 1:]
    is_abs = (len(dir_seg) > 1 and dir_seg.startswith("/")) or (
        len(dir_seg) >= 3
        and dir_seg[0].isascii() and dir_seg[0].isalpha()
        and dir_seg[1] == ":"
        and dir_seg[2] in "/\\"
    )
    if not (is_abs or dir_seg == "."):
        return raw
    if suffix.startswith(";"):
        basename = suffix[1:]
        if basename and ";" not in basename and "/" not in basename and "\\" not in basename:
            return ("<WORKDIR>;" + suffix).encode("utf-8")
        return raw
    parts = suffix.split(";")
    if len(parts) < 2:
        return raw
    basename, middle = parts[-1], parts[:-1]
    if not basename or "/" in basename or "\\" in basename:
        return raw
    for seg in middle:
        if not seg or seg[0] in "/\\" or any(c.isspace() or c == ";" for c in seg):
            return raw
    return ("<WORKDIR>;" + suffix).encode("utf-8")


def _normalize_backing_name(raw: bytes) -> bytes:
    # Mirror of Rust `parity_mask::normalize_backing_name_bytes`
    # (BACKING-NAME-HASH): a whole string of the form
    # `_<digits><prop>` (1-10 ASCII digits, no leading zero unless
    # the run is a single `0`, then an identifier) has the digit
    # prefix replaced by `<HASH>`; the property suffix is kept
    # verbatim. Anything else (including non-UTF-8) is unchanged.
    try:
        s = raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw
    if not s.startswith("_"):
        return raw
    rest = s[1:]
    digit_len = 0
    while digit_len < len(rest) and rest[digit_len].isascii() and rest[digit_len].isdigit():
        digit_len += 1
    if digit_len == 0 or digit_len > 10:
        return raw
    digits, prop = rest[:digit_len], rest[digit_len:]
    if len(digits) > 1 and digits.startswith("0"):
        return raw
    if not prop:
        return raw
    first = prop[0]
    if not (first.isascii() and (first.isalpha() or first in "_$")):
        return raw
    if not all(c.isascii() and (c.isalnum() or c in "_$") for c in prop):
        return raw
    return ("_<HASH>" + prop).encode("utf-8")


def _oob(tag: bytes, idx: int) -> bytes:
    e = Enc()
    e.t(0x3F)
    e.b += tag
    e.u64(idx)
    return e.done()


class Reader:
    __slots__ = ("d", "p")

    def __init__(self, data: bytes) -> None:
        self.d, self.p = data, 0

    def take(self, n: int) -> bytes:
        if self.p + n > len(self.d):
            raise CanonError(f"eof at {self.p} (need {n})")
        out = self.d[self.p:self.p + n]
        self.p += n
        return out

    def u8(self) -> int:
        return self.take(1)[0]

    def u16(self) -> int:
        return struct.unpack("<H", self.take(2))[0]

    def u30(self) -> int:
        # Java BytecodeBuffer.readU32 stepwise form, 32-bit wrapping.
        r = self.u8()
        if r & 0x80 == 0:
            return r
        r = (r & 0x7F) | (self.u8() << 7)
        if r & 0x4000 == 0:
            return r
        r = (r & 0x3FFF) | (self.u8() << 14)
        if r & 0x200000 == 0:
            return r
        r = (r & 0x1FFFFF) | (self.u8() << 21)
        if r & 0x10000000 == 0:
            return r
        return ((r & 0x0FFFFFFF) | ((self.u8() << 28) & 0xFFFFFFFF)) & 0xFFFFFFFF

    def s32(self) -> int:
        v = self.u30()
        return v - 0x100000000 if v & 0x80000000 else v

    def s24(self) -> int:
        b = self.take(3)
        v = b[0] | (b[1] << 8) | (b[2] << 16)
        return v - (1 << 24) if v & 0x800000 else v


def _read_pool(r: Reader, dummy, read_one) -> list:
    count = r.u30()
    vals = [dummy]
    for _ in range(count - 1) if count else range(0):
        vals.append(read_one(r))
    return vals


def _parse_traits(r: Reader) -> list:
    traits = []
    for _ in range(r.u30()):
        name = r.u30()
        attr = r.u8()
        kind = attr & 0x0F
        val = None
        if kind in (0, 6):
            a, b, vindex = r.u30(), r.u30(), r.u30()
            if vindex != 0:
                val = (vindex, r.u8())
        elif kind in (1, 2, 3, 5):
            a, b = r.u30(), r.u30()
        elif kind == 4:
            a, b = r.u30(), r.u30()
        else:
            raise CanonError(f"bad trait kind {kind}")
        md = [r.u30() for _ in range(r.u30())] if attr & 0x40 else []
        traits.append((name, attr, a, b, val, md))
    return traits


class Abc:
    def __init__(self, data: bytes) -> None:
        r = Reader(data)
        self.minor, self.major = r.u16(), r.u16()
        self.ints = _read_pool(r, 0, lambda rr: rr.s32())
        self.uints = _read_pool(r, 0, lambda rr: rr.u30())
        self.doubles = _read_pool(r, b"\x00" * 8, lambda rr: rr.take(8))
        if self.minor >= 17:
            self.decimals = _read_pool(r, b"\x00" * 16, lambda rr: rr.take(16))
        else:
            self.decimals = [b"\x00" * 16]
        self.strings = _read_pool(r, b"", lambda rr: rr.take(rr.u30()))
        self.namespaces = _read_pool(r, (0, 0), lambda rr: (rr.u8(), rr.u30()))
        self.nssets = _read_pool(r, [], lambda rr: [rr.u30() for _ in range(rr.u30())])
        self.multinames = _read_pool(r, None, self._read_mn)
        self.methods = [self._read_method(r) for _ in range(r.u30())]
        self.metadatas = [self._read_metadata(r) for _ in range(r.u30())]
        # One count covers both instances and classes (no second count).
        self.instances = [self._read_instance(r) for _ in range(r.u30())]
        self.classes = [(r.u30(), _parse_traits(r)) for _ in range(len(self.instances))]
        self.scripts = []
        for _ in range(r.u30()):
            init = r.u30()
            self.scripts.append((init, _parse_traits(r)))
        self.bodies = [self._read_body(r) for _ in range(r.u30())]
        if r.p != len(data):
            raise CanonError(f"trailing {len(data) - r.p} bytes")

    @staticmethod
    def _read_mn(r: Reader):
        kind = r.u8()
        if kind in (0x07, 0x0D):
            return (kind, r.u30(), r.u30(), [])
        if kind in (0x09, 0x0E):
            return (kind, r.u30(), r.u30(), [])
        if kind in (0x0F, 0x10):
            return (kind, r.u30(), 0, [])
        if kind in (0x11, 0x12):
            return (kind, 0, 0, [])
        if kind in (0x1B, 0x1C):
            return (kind, r.u30(), 0, [])
        if kind == 0x1D:
            name = r.u30()
            return (kind, name, 0, [r.u30() for _ in range(r.u30())])
        raise CanonError(f"bad multiname kind 0x{kind:02x}")

    @staticmethod
    def _read_method(r: Reader):
        pc = r.u30()
        ret = r.u30()
        params = [r.u30() for _ in range(pc)]
        name = r.u30()
        flags = r.u8()
        opt = [(r.u30(), r.u8()) for _ in range(r.u30())] if flags & 0x08 else []
        pnames = [r.u30() for _ in range(pc)] if flags & 0x80 else []
        return (ret, params, name, flags, opt, pnames)

    @staticmethod
    def _read_metadata(r: Reader):
        name = r.u30()
        items = [(r.u30(), r.u30()) for _ in range(r.u30())]
        return (name, items)

    @staticmethod
    def _read_instance(r: Reader):
        name, sup, flags = r.u30(), r.u30(), r.u8()
        prot = r.u30() if flags & 0x08 else None
        ifaces = [r.u30() for _ in range(r.u30())]
        iinit = r.u30()
        return (name, sup, flags, prot, ifaces, iinit, _parse_traits(r))

    def _read_body(self, r: Reader):
        method, max_stack, locals_, init_scope, max_scope = (r.u30() for _ in range(5))
        code = r.take(r.u30())
        excs = []
        for _ in range(r.u30()):
            frm, to, target, ty = r.u30(), r.u30(), r.u30(), r.u30()
            var = r.u30() if self.minor != 15 else 0
            excs.append((frm, to, target, ty, var))
        return {
            "method": method, "max_stack": max_stack, "locals": locals_,
            "init_scope": init_scope, "max_scope": max_scope, "code": code,
            "excs": excs, "traits": _parse_traits(r),
        }

    # -- pool keys -------------------------------------------------------
    def key_int(self, i: int) -> bytes:
        if i < len(self.ints):
            e = Enc(); e.t(0x69); e.i64(self.ints[i]); return e.done()
        return _oob(b"i", i)

    def key_uint(self, i: int) -> bytes:
        if i < len(self.uints):
            e = Enc(); e.t(0x75); e.u64(self.uints[i]); return e.done()
        return _oob(b"u", i)

    def key_double(self, i: int) -> bytes:
        if i < len(self.doubles):
            e = Enc(); e.t(0x64); e.b += self.doubles[i]; return e.done()
        return _oob(b"d", i)

    def key_decimal(self, i: int) -> bytes:
        if i < len(self.decimals):
            e = Enc(); e.t(0x65); e.b += self.decimals[i]; return e.done()
        return _oob(b"e", i)

    def key_string(self, i: int) -> bytes:
        if i < len(self.strings):
            e = Enc(); e.t(0x73); e.bs(_normalize_backing_name(_normalize_debug_path(self.strings[i]))); return e.done()
        return _oob(b"s", i)

    def key_ns(self, i: int) -> bytes:
        if i == 0:
            return b"N"
        if i < len(self.namespaces):
            kind, name = self.namespaces[i]
            e = Enc(); e.t(0x6E); e.u8(kind); e.bs(self.key_string(name)); return e.done()
        return _oob(b"n", i)

    def key_nsset(self, i: int) -> bytes:
        if i == 0:
            return b"T"
        if i < len(self.nssets):
            e = Enc(); e.t(0x74)
            keys = sorted(self.key_ns(x) for x in self.nssets[i])
            e.u64(len(keys))
            for k in keys:
                e.bs(k)
            return e.done()
        return _oob(b"t", i)

    def key_mn(self, i: int, depth: int = 0) -> bytes:
        if i == 0:
            return b"M"
        if i >= len(self.multinames):
            return _oob(b"m", i)
        if depth > MN_DEPTH:
            e = Enc(); e.t(0x58); e.u64(i); return e.done()
        kind, a, b, params = self.multinames[i]
        e = Enc(); e.t(kind)
        if kind in (0x07, 0x0D):
            e.bs(self.key_ns(a)); e.bs(self.key_string(b))
        elif kind in (0x09, 0x0E):
            e.bs(self.key_string(a)); e.bs(self.key_nsset(b))
        elif kind in (0x0F, 0x10):
            e.bs(self.key_string(a))
        elif kind in (0x11, 0x12):
            pass
        elif kind in (0x1B, 0x1C):
            e.bs(self.key_nsset(a))
        elif kind == 0x1D:
            e.bs(self.key_mn(a, depth + 1))
            e.u64(len(params))
            for p in params:
                e.bs(self.key_mn(p, depth + 1))
        return e.done()

    def value_key(self, kind: int, val: int) -> bytes:
        if kind == 0x01:
            return self.key_string(val)
        if kind == 0x02:
            return self.key_decimal(val)
        if kind == 0x03:
            return self.key_int(val)
        if kind == 0x04:
            return self.key_uint(val)
        if kind == 0x06:
            return self.key_double(val)
        if kind in (0x05, 0x08, 0x16, 0x17, 0x18, 0x19, 0x1A):
            return self.key_ns(val)
        e = Enc(); e.t(0x76); e.u8(kind); e.u64(val); return e.done()

    def metadata_keys(self) -> list:
        out = []
        for name, items in self.metadatas:
            e = Enc(); e.t(0x45); e.bs(self.key_string(name)); e.u64(len(items))
            for k, v in items:
                e.bs(self.key_string(k)); e.bs(self.key_string(v))
            out.append(e.done())
        return out

    def key_metadata(self, i: int, keys: list) -> bytes:
        return keys[i] if i < len(keys) else _oob(b"E", i)

    def sig_enc(self, m) -> bytes:
        ret, params, name, flags, opt, pnames = m
        e = Enc(); e.t(0x47); e.bs(self.key_mn(ret)); e.u64(len(params))
        for p in params:
            e.bs(self.key_mn(p))
        e.bs(self.key_string(name)); e.u8(flags); e.u64(len(opt))
        for val, kind in opt:
            e.u8(kind); e.bs(self.value_key(kind, val))
        e.u64(len(pnames))
        for n in pnames:
            e.bs(self.key_string(n))
        return e.done()


