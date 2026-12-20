"""Shared helpers for deterministic link-swc fabricated cases (stdlib only)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import hashlib
import os
import random as _random
import re
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "gen_shared"))
from abc_canon import NotSwfError, doabc_sha256  # noqa: E402
from abc_canon import swf_doabc_sha256 as _swf_doabc_sha256  # noqa: E402


def swf_abc_sha256(path: Path) -> list:
    """Canonical ABC hashes of a SWF's DoABC tags (Tier A); [] when the
    file is missing/not a SWF. Bad ABCs raise (fail the bless loudly)."""
    try:
        return _swf_doabc_sha256(path.read_bytes())
    except (NotSwfError, FileNotFoundError):
        return []


def mask_gen_names(s: str) -> str:
    """Mask run-varying generated-class identity hashes (mirrors the
    css-media generator and the Rust harness `mask_gen_names` exactly):
    font embeds, CSS `Embed()` classes, FXG text classes."""
    def _gen(m: re.Match) -> str:
        return m.group(1).rstrip("_") + "_<HASH>"

    s = re.sub(r"(__embed__font_[A-Za-z0-9_]*?)_?\d{6,}(?=\.as[\"']|[\"'.:\s,)])",
                _gen, s)
    s = re.sub(r"(_Text_?)\d{6,}(?=\.as[\"']|[\"'.:\s,)])",
                lambda m: m.group(1).rstrip("_") + "<HASH>", s)
    s = re.sub(r"(_class_embed_[A-Za-z0-9_]*?)((?:_?\d{6,})+)(?=\.as[\"']|[\"'.:\s,)])",
                lambda m: m.group(1).rstrip("_") + "_<HASH>", s)
    return s


SEED = 20261211

FLEX_HOME = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
JAVA_COV = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
JACOCO_HOME = os.environ.get("JACOCO_HOME", os.path.expanduser("~/tmp/coverage/jacoco-0.8.16"))
JACOCO_AGENT = os.environ.get("JACOCO_AGENT", os.path.join(JACOCO_HOME, "lib", "jacocoagent.jar"))

REPO = Path(__file__).resolve().parents[4]
GEN = Path(__file__).resolve().parent
AREA_ROOT = GEN.parent
ASSETS = AREA_ROOT / "assets"

TAG_NAMES = {
    0: "End", 1: "ShowFrame", 2: "DefineShape", 4: "PlaceObject",
    5: "RemoveObject", 6: "DefineBits", 8: "JPEGTables",
    9: "SetBackgroundColor", 11: "DefineText", 12: "DoAction",
    14: "DefineSound", 19: "SoundStreamHead", 20: "DefineBitsLossless",
    21: "DefineBitsJPEG2", 22: "DefineShape2", 24: "Protect",
    26: "PlaceObject2", 32: "DefineShape3", 33: "DefineText2",
    34: "DefineButton2", 35: "DefineBitsJPEG3", 36: "DefineBitsLossless2",
    37: "DefineEditText", 39: "DefineSprite", 43: "FrameLabel",
    45: "SoundStreamHead2", 46: "DefineMorphShape", 48: "DefineFontName",
    56: "ExportAssets", 57: "ImportAssets", 59: "DefineFontInfo",
    60: "DefineSoundV", 69: "FileAttributes", 70: "PlaceObject3",
    71: "ImportAssets2", 72: "DoInitAction", 73: "DefineVideoStream",
    74: "VideoFrame", 75: "DefineFontInfo2", 76: "DebugID",
    77: "EnableDebugger", 78: "ScriptLimits", 79: "SetTabIndex",
    82: "DoABC", 83: "DefineShape4", 84: "DefineMorphShape2",
    86: "SceneFrameData", 87: "DefineBinaryData", 88: "StartSound2",
    91: "DefineFont4",
}

# Exact flex2.tools classes counted as area (PreLink/PostLink/Target are the
# linker pipeline; the rest of flex2.tools belongs to other areas).
TOOLS_AREA_CLASSES = frozenset({"PreLink", "PostLink", "Target"})


def rng_for(*parts: str) -> _random.Random:
    key = "|".join([str(SEED), *parts])
    digest = hashlib.sha256(key.encode()).digest()
    return _random.Random(int.from_bytes(digest[:8], "big"))


def in_area(package: str, cls: str) -> bool:
    if package == "flex2.compiler.swc" or package.startswith("flex2.compiler.swc."):
        return True
    if package == "flex2.linker" or package.startswith("flex2.linker."):
        return True
    if package == "flex2.tools":
        name = cls.split("$")[0]
        if name.endswith(".java"):
            name = name[:-5]
        return name.split(".")[-1] in TOOLS_AREA_CLASSES
    return False



_FONT_CAST = ('.: class java.lang.String cannot be cast to class '
              'java.util.List (java.lang.String and java.util.List are in '
              "module java.base of loader 'bootstrap')")


def _fontface_canon(text):
    nl = text.find("\n")
    if nl < 0:
        return None
    first, rest = text[:nl + 1], text[nl + 1:]
    marker = ": Error: Unable to create source "
    at = first.find(marker)
    if at < 0:
        return None
    start = at + len(marker)
    end = first.find(_FONT_CAST, start)
    if end < 0:
        return None
    token = first[start:end]
    if (not token or "__embed__font_" not in token
            or not token.endswith("<HASH>")
            or any(c.isspace() for c in token)):
        return None
    if first[end + len(_FONT_CAST):].strip():
        return None
    return (first[:at] + ": Error: multiple @font-face sources are "
            "not supported\n" + rest)


_JAVA_KINDS = {
    "flex2.compiler.media.LosslessImageTranscoder": "LosslessImage",
    "flex2.compiler.media.JPEGTranscoder": "Jpeg",
    "flex2.compiler.media.FontTranscoder": "Font",
    "flex2.compiler.media.MovieTranscoder": "Movie",
    "flex2.compiler.media.PBJTranscoder": "Pbj",
    "flex2.compiler.media.SkinTranscoder": "Skin",
    "flex2.compiler.media.SVGTranscoder": "Svg",
    "flex2.compiler.media.XMLTranscoder": "Xml",
    "flex2.compiler.media.DataTranscoder": "Data",
    "flex2.compiler.media.SoundTranscoder": "Mp3Sound",
}
_BADATTR_RE = re.compile(
    r"transcoding parameter '[^'\n]*' is not supported by "
    r"'(flex2\.compiler\.media\.[A-Za-z]+)'")


def _bad_attr_canon(text):
    if " is not supported by 'flex2.compiler.media." not in text:
        return None
    for m in _BADATTR_RE.finditer(text):
        if m.group(1) not in _JAVA_KINDS:
            return None
    def repl(m):
        return m.group(0).replace(m.group(1), _JAVA_KINDS[m.group(1)])
    return _BADATTR_RE.sub(repl, text)


def mask_diag_shape(text: str) -> str:
    # DIAG-SHAPE twin (golden-harness tests/fabricated/diag_shape.rs):
    # whole-stderr Java crash shapes collapse to the port's clean
    # lines, preserving path / destination id; anything else verbatim.
    m = re.fullmatch(
        r"java\.io\.FileNotFoundException: (?P<path>.+\.tmp)"
        r" \(No such file or directory\)\n"
        r"(?:\tat \S+\((?:Native Method|\S+\.java:\d+)\)\n)+", text)
    if m and m.group("path").rsplit("/", 1)[-1][:-4]:
        return (f"error: cannot create output '{m.group('path')}':"
                " No such file or directory\n")
    m = re.fullmatch(
        r"flex\.messaging\.config\.ConfigurationException: Destination"
        r" '(?P<id>[^']+)' must specify at least one channel\.\n"
        r"Error: Cannot invoke \"java\.util\.List\.iterator\(\)\" because"
        r" the return value of"
        r" \"flex2\.compiler\.config\.ServicesDependenciesWrapper"
        r"\.getChannelClasses\(\)\" is null\n", text)
    if m:
        return (f"Error: destination '{m.group('id')}' must specify"
                " at least one channel.\n")
    canon = _fontface_canon(text)
    if canon is not None:
        return canon
    canon = _bad_attr_canon(text)
    if canon is not None:
        return canon
    return text


def norm(text: str, work: str, flex: str, ws: str) -> str:
    text = text.replace("\r\n", "\n")
    text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>")
    text = text.replace(ws, "<WORKSPACE>")
    text = re.sub(r'mod="-?\d+"', 'mod="<MOD>"', text)
    text = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", text)
    lines = [ln.rstrip() for ln in text.split("\n")]
    s = "\n".join(lines)
    while s.endswith("\n\n"):
        s = s[:-1]
    if s and not s.endswith("\n"):
        s += "\n"
    return mask_diag_shape(s)


def canon_lines(text: str, work: str, flex: str, ws: str) -> str:
    s = mask_gen_names(norm(text, work, flex, ws))
    # -benchmark prints run-varying perf counters; mask them (same class of
    # canonicalization as mod= masking: volatile numbers, zero signal).
    s = re.sub(r"\d+ms\b", "<N>ms", s)
    s = re.sub(r"(?m)^Total time:.*$", "Total time: <T>", s)
    s = re.sub(r"(?m)^Peak memory usage:.*$", "Peak memory usage: <MEM>", s)
    blocks = [b for b in s.split("\n\n") if b.strip()]

    def is_diag(b: str) -> bool:
        first = b.split("\n", 1)[0]
        return ": Error:" in first or ": Warning:" in first

    if len(blocks) > 1 and all(is_diag(b) for b in blocks):
        s = "\n\n".join(b.rstrip() for b in sorted(blocks)) + "\n"
    return s


def mask_locale_swc_owner(text: str) -> str:
    # The SWC owning a locale bundle is a per-run lottery of the reference
    # compiler (identical <file mod> across candidate rb SWCs; fresh runs
    # on identical inputs flip attribution). Mask the SWC basename, keep
    # locale + bundle filename + def identity. Mirrors the Rust harness.
    return re.sub(r"/[^/\s\"]+\.swc\$locale/", "/<RB>.swc$locale/", text)


def canon_link(text: str, work: str, flex: str, ws: str,
               mask_sizes: bool = False) -> str:
    s = mask_locale_swc_owner(mask_gen_names(norm(text, work, flex, ws)))
    s = s.replace('="<WORKDIR>/', '="')
    if mask_sizes:
        # `link_sizes_masked` cases: Debug-mode masking (Rust SizeMode::Debug).
        s = re.sub(r'size="\d+"', 'size="<SIZE>"', s)
        s = re.sub(r'optimizedsize="\d+"', 'optimizedsize="<SIZE>"', s)
    out, run = [], []
    run_kind = None
    for line in s.split("\n"):
        t = line.lstrip()
        kind = next(
            (k for k in ("def", "pre", "dep", "ext", "missing")
             if (t.startswith(f"<{k} ") or t.startswith(f"<{k}/>"))
             and t.rstrip().endswith("/>")),
            None,
        )
        if kind is not None and kind == run_kind:
            run.append(line)
        elif kind is not None:
            run.sort()
            out.extend(run)
            run.clear()
            run_kind = kind
            run.append(line)
        else:
            run.sort()
            out.extend(run)
            run.clear()
            run_kind = None
            out.append(line)
    run.sort()
    out.extend(run)
    s = "\n".join(out)
    spans = [m.span() for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
    if len(spans) >= 2:
        blocks = sorted(s[a:b] for a, b in spans)
        o, prev = "", 0
        for (a, b), blk in zip(spans, blocks):
            o += s[prev:a] + blk
            prev = b
        s = o + s[prev:]
    return s


def _normalize_catalog_spacing(text: str) -> str:
    """Intra-tag catalog spacing mask (mirrors the Rust
    `normalize_catalog_tag_spacing` in golden-harness
    `tests/fabricated/json.rs` exactly): Java `CatalogWriter`
    spellings (space before `=` in the declaration, trailing
    space before `>` on start tags, multiple spaces before
    `/>`) collapse to the genco spaced form (no space before
    `=`/`>`, exactly one before `/>`). Quote-aware: spaces
    inside attribute values are content and survive; attribute
    order and inter-element layout are preserved."""
    chars = list(text)
    out: list[str] = []
    in_tag = False
    in_quote = False
    i = 0
    while i < len(chars):
        c = chars[i]
        if in_quote:
            out.append(c)
            if c == '"':
                in_quote = False
            i += 1
            continue
        if c == '"':
            in_quote = True
            out.append(c)
            i += 1
        elif c == '<':
            in_tag = True
            out.append(c)
            i += 1
        elif c == '>':
            in_tag = False
            out.append(c)
            i += 1
        elif in_tag and c in ' \t':
            j = i
            while j < len(chars) and chars[j] in ' \t':
                j += 1
            if j < len(chars) and chars[j] in '=>':
                i = j  # drop spacing before `=` / `>`
            elif j + 1 < len(chars) and chars[j] == '/' and chars[j + 1] == '>':
                out.append(' ')  # exactly one space before `/>`
                i = j
            else:
                out.extend(chars[i:j])
                i = j
        else:
            out.append(c)
            i += 1
    return ''.join(out)


_SORTABLE_KINDS = ("component", "library", "script", "dep", "def",
                   "metadata", "digest", "file")


def _sortable_block(lines, i):
    # Mirror of Rust `catalog_canon::sortable_block`: returns
    # (kind, indent, end) for a sortable element block at line i.
    line = lines[i]
    indent = len(line) - len(line.lstrip(" "))
    trimmed = line.lstrip()
    if (not trimmed.startswith("<") or trimmed.startswith("</")
            or trimmed.startswith("<?") or trimmed.startswith("<!")):
        return None
    kind = ""
    for ch in trimmed[1:]:
        if ch in " >/":
            break
        kind += ch
    if kind not in _SORTABLE_KINDS:
        return None
    if trimmed.endswith("/>"):
        return (kind, indent, i + 1)
    close = "</" + kind + ">"
    depth = 0
    for j in range(i, len(lines)):
        cand = lines[j]
        text = cand.lstrip()
        cand_indent = len(cand) - len(text)
        if text.startswith("<" + kind + " ") or text.startswith("<" + kind + ">"):
            depth += 1
        elif text == close and cand_indent == indent:
            depth -= 1
            if depth == 0:
                return (kind, indent, j + 1)
    return None


def _sortable_block_text(lines, a, b):
    if b - a <= 1:
        return lines[a]
    inner = _sort_element_runs(lines[a + 1:b - 1])
    return "\n".join([lines[a]] + inner + [lines[b - 1]])


def _sort_element_runs(lines):
    # Mirror of Rust `catalog_canon::sort_element_runs`: sort
    # maximal consecutive same-kind, same-indent element runs.
    out = []
    i = 0
    while i < len(lines):
        blk = _sortable_block(lines, i)
        if blk is None:
            out.append(lines[i])
            i += 1
            continue
        kind, indent, end = blk
        blocks = [_sortable_block_text(lines, i, end)]
        j = end
        while True:
            nxt = _sortable_block(lines, j) if j < len(lines) else None
            if nxt is None or nxt[0] != kind or nxt[1] != indent:
                break
            blocks.append(_sortable_block_text(lines, j, nxt[2]))
            j = nxt[2]
        if len(blocks) > 1:
            blocks.sort()
        out.extend(blocks)
        i = j
    return out


def canon_catalog(text: str, sort_scripts: bool = False) -> str:
    text = _normalize_catalog_spacing(text)
    s = re.sub(r'mod="-?\d+"', 'mod="<MOD>"', text)
    s = re.sub(r'value="[0-9a-fA-F]{16,}"', 'value="<DIGEST>"', s)
    s = re.sub(r'signatureChecksum="\d+"', 'signatureChecksum="<SIG>"', s)
    lines = [ln.rstrip() for ln in s.replace("\r\n", "\n").split("\n")]
    s = "\n".join(_sort_element_runs(lines)) + "\n"
    if sort_scripts:
        # `catalog_scripts_sorted` cases: sort whole <script> blocks
        # (mirrors Rust `canon_catalog_sorted`).
        spans = [m.span() for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
        if len(spans) >= 2:
            blocks = sorted(s[a:b] for a, b in spans)
            o, prev = "", 0
            for (a, b), blk in zip(spans, blocks):
                o += s[prev:a] + blk
                prev = b
            s = o + s[prev:]
    return s


def _mask_rdf_alt_li_order(payload: bytes) -> bytes:
    """Sort `<rdf:li ...>...</rdf:li>` children inside each
    `<rdf:Alt>...</rdf:Alt>` block (length-preserving). Java
    `MetadataConfiguration.toString()` iterates HashMap entries
    (`MetadataConfiguration.java:72-77,:88-94`), so rdf:li order is
    nondeterministic; XMP/RDF Alt is selected by xml:lang, not
    position. Mirrors Rust `mask_rdf_alt_li_order` (RDF-ALT-ORDER)."""
    alt_open, alt_close = b"<rdf:Alt>", b"</rdf:Alt>"
    li_open, li_close = b"<rdf:li ", b"</rdf:li>"
    out = payload
    search = 0
    while search < len(out):
        a0 = out.find(alt_open, search)
        if a0 < 0:
            break
        start = a0 + len(alt_open)
        a1 = out.find(alt_close, start)
        if a1 < 0:
            break
        block = out[start:a1]
        items = []
        j = 0
        malformed = False
        while j < len(block):
            if not block[j:].startswith(li_open):
                malformed = True
                break
            k = block.find(li_close, j)
            if k < 0:
                malformed = True
                break
            k += len(li_close)
            items.append(block[j:k])
            j = k
        if not malformed and j == len(block) and len(items) > 1:
            items_sorted = sorted(items)
            out = out[:start] + b"".join(items_sorted) + out[a1:]
        search = a1 + len(alt_close)
    return out


def _mask_dc_date(payload: bytes) -> bytes:
    """`<dc:date>...</dc:date>` -> `<dc:date/>` in one payload, then
    canonicalize `rdf:Alt` li order (mirrors Rust `mask_swf` applied
    per tag payload; RDF-ALT-ORDER)."""
    open_, close = b"<dc:date>", b"</dc:date>"
    out = bytearray()
    i = 0
    while i < len(payload):
        if payload[i:i + len(open_)] == open_:
            j = payload.find(close, i + len(open_))
            if j >= 0:
                out += b"<dc:date/>"
                i = j + len(close)
                continue
        out.append(payload[i])
        i += 1
    return _mask_rdf_alt_li_order(bytes(out))


def _sort_symbol_class_entries(payload: bytes) -> bytes:
    # Mirror of Rust `swf::sort_symbol_class_entries`.
    entries = []
    pos = 0
    while pos < len(payload):
        if pos + 2 > len(payload):
            return payload
        nul = payload.find(b"\x00", pos + 2)
        if nul < 0:
            return payload
        entries.append(payload[pos:nul + 1])
        pos = nul + 1
    entries.sort()
    return b"".join(entries)


def masked_swf_digest(data: bytes) -> str | None:
    """Masked decompressed-content digest of one SWF (SWC-MASKED-BODY).

    Byte-for-byte mirror of Rust `golden_harness::swf::masked_swf_digest`:
    tags split on the raw decompressed body, `<dc:date>` masked and
    `rdf:Alt` li order canonicalized per payload, then per tag
    `u16le code || u32le len || normalized` fed to
    SHA-256 where normalized is: DoABC (82) -> canonical ABC hash bytes,
    ProductInfo (41) -> compilation-date last 8 bytes zeroed,
    EnableDebugger2 (64) -> reserved first 2 bytes zeroed
    (TagEncoder.java:1950; non-behavioral, any value accepted),
    SymbolClass (76) -> entries sorted (order not observable,
    section 5.2; malformed payloads verbatim), else
    the dc-masked payload verbatim. Consecutive DoABC entries within
    one frame segment are sorted by hash (cross-ShowFrame moves still
    diverge). None when unparseable."""
    if data[:3] == b"CWS":
        try:
            body = zlib.decompress(data[8:])
        except zlib.error:
            return None
    elif data[:3] == b"FWS":
        body = data[8:]
    else:
        return None
    if not body:
        return None
    pos = 1 + (((body[0] >> 3) * 4 + 7) // 8) + 4
    h = hashlib.sha256()
    pending: list[bytes] = []

    def emit(code: int, norm: bytes) -> None:
        h.update(struct.pack("<H", code))
        h.update(struct.pack("<I", len(norm)))
        h.update(norm)

    def flush() -> None:
        for norm in sorted(pending):
            emit(82, norm)
        pending.clear()

    while pos + 2 <= len(body):
        hdr = int.from_bytes(body[pos:pos + 2], "little")
        pos += 2
        code, ln = hdr >> 6, hdr & 0x3F
        if ln == 0x3F:
            if pos + 4 > len(body):
                return None
            ln = int.from_bytes(body[pos:pos + 4], "little")
            pos += 4
        payload = body[pos:pos + ln]
        if len(payload) != ln:
            return None
        masked = _mask_dc_date(payload)
        if code == 82:
            try:
                norm = doabc_sha256(masked).encode()
            except Exception:
                return None
        elif code == 41:
            b = bytearray(masked)
            if len(b) >= 8:
                b[-8:] = b"\x00" * 8
            norm = bytes(b)
        elif code == 64:
            b = bytearray(masked)
            if len(b) >= 2:
                b[:2] = b"\x00\x00"
            norm = bytes(b)
        elif code == 76:
            norm = _sort_symbol_class_entries(masked)
        else:
            norm = masked
        if code == 82:
            pending.append(norm)
        else:
            flush()
            emit(code, norm)
        pos += ln
        if code == 0:
            break
    flush()
    return h.hexdigest()


def swf_tags(path: Path) -> tuple[list, int | None]:
    try:
        raw = path.read_bytes()
    except FileNotFoundError:
        return ([], None)
    if raw[:3] != b"CWS":
        return ([["Raw", len(raw)]], len(raw))
    try:
        body = zlib.decompress(raw[8:])
    except zlib.error:
        return ([["BadZlib", len(raw)]], len(raw))
    pos = 0
    nbits = body[0] >> 3
    pos = 1 + ((nbits * 4 + 7) // 8)
    pos += 4
    tags: list = []
    while pos + 2 <= len(body):
        hdr = int.from_bytes(body[pos:pos + 2], "little")
        pos += 2
        code, ln = hdr >> 6, hdr & 0x3F
        if ln == 0x3F:
            ln = int.from_bytes(body[pos:pos + 4], "little")
            pos += 4
        tags.append([TAG_NAMES.get(code, f"Tag{code}"), ln])
        pos += ln
        if code == 0:
            break
    return (tags, len(raw))
