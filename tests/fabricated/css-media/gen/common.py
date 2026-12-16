"""Shared helpers for deterministic css-media case generation (stdlib only)."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import hashlib
import random as _random
import re
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "gen_shared"))
from abc_canon import NotSwfError, swf_doabc_sha256 as _swf_doabc_sha256  # noqa: E402


def swf_abc_sha256(path: Path) -> list:
    """Canonical ABC hashes of a SWF's DoABC tags (Tier A); [] when the
    file is missing/not a SWF. Bad ABCs raise (fail the bless loudly)."""
    try:
        return _swf_doabc_sha256(path.read_bytes())
    except (NotSwfError, FileNotFoundError):
        return []


SEED = 20261211


def rng_for(*parts: str) -> _random.Random:
    key = "|".join([str(SEED), *parts])
    digest = hashlib.sha256(key.encode()).digest()
    return _random.Random(int.from_bytes(digest[:8], "big"))


def pick(rng: _random.Random, items: list) -> str:
    return items[rng.randrange(len(items))]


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

# Packages counted as "area" for greedy coverage credit.
AREA_PREFIXES = (
    "flex2.compiler.css.",
    "flex2.compiler.media.",
    "flex2.compiler.fxg.",
    "flash.css.",
    "flash.svg.",
    "flash.fonts.",
    "flash.graphics.",
    "com.adobe.fxg.",
    "com.adobe.internal.fxg.",
)


def in_area(pkg: str) -> bool:
    return any(pkg == p.rstrip(".") or pkg.startswith(p) for p in AREA_PREFIXES)


def mask_gen_names(s: str) -> str:
    """Mask run-varying generated-class identity hashes.

    Font embeds get `__embed__font_<alias>_<hash>` / CSS `Embed()` gets
    `_class_embed_<file>_<hash>[_<hash>]`, FXG text gets `<view>_Text<hash>`
    (sometimes with extra `_`), each with a fresh JVM identity hash every
    run. The names' digit counts also vary, so replacements are fixed
    width. Applied to link-reports and to stdout/stderr diagnostics that
    echo these names.
    """
    def _gen(m: re.Match) -> str:
        return m.group(1).rstrip("_") + "_<HASH>"

    s = re.sub(r"(__embed__font_[A-Za-z0-9_]*?)_?\d{6,}(?=\.as[\"']|[\"'.:\s,)])",
                _gen, s)
    s = re.sub(r"(_Text_?)\d{6,}(?=\.as[\"']|[\"'.:\s,)])",
                lambda m: m.group(1).rstrip("_") + "<HASH>", s)
    s = re.sub(r"(_class_embed_[A-Za-z0-9_]*?)((?:_?\d{6,})+)(?=\.as[\"']|[\"'.:\s,)])",
                lambda m: m.group(1).rstrip("_") + "_<HASH>", s)
    return s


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


def canon_link(text: str, work: str, flex: str, ws: str) -> str:
    s = mask_locale_swc_owner(mask_gen_names(norm(text, work, flex, ws)))
    s = s.replace('="<WORKDIR>/', '="')
    # A masked name still has a varying digit count run to run, so the
    # generated script's size/optimizedsize varies too. Mask sizes only on
    # scripts containing a masked hash; every other script keeps its exact
    # size.
    def _mask_block(m: re.Match) -> str:
        blk = m.group(0)
        if "<HASH>" in blk:
            blk = re.sub(r'\s(size|optimizedsize)="\d+"', r' \1="<SIZE>"', blk)
        return blk

    s = re.sub(r"<script\b.*?</script>", _mask_block, s, flags=re.S)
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


EMBEDCSS_CASE = "cm-v-embedcss-00"


def sort_definebits_runs(tags: list) -> list:
    """Sort each maximal consecutive DefineBits run by (name, size).

    (a)-lite mirror of the Rust harness canon (runner.rs
    `sort_definebits_runs`, allowlisted to cm-v-embedcss-00 only): the
    reference CSS-embed bitmap order is workdir-path-keyed, so the
    blessed order varies with the run root. Runs never merge across
    non-bitmap tags. Key matches Rust tuple order (name, Option size
    with None first)."""
    out = [list(t) for t in tags]
    i = 0
    while i < len(out):
        if str(out[i][0]).startswith("DefineBits"):
            j = i + 1
            while j < len(out) and str(out[j][0]).startswith("DefineBits"):
                j += 1
            out[i:j] = sorted(out[i:j],
                                key=lambda t: (str(t[0]), t[1] if len(t) > 1 and t[1] is not None else -1))
            i = j
        else:
            i += 1
    return out


def swf_tags(path, case_id: str | None = None) -> tuple[list, int | None]:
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
    if case_id == EMBEDCSS_CASE:
        tags = sort_definebits_runs(tags)
    return (tags, len(raw))
