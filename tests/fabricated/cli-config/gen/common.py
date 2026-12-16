#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Shared helpers for the fabricated cli-config generators.

Fingerprint (no SWF bytes stored): exit code, normalized stdout/stderr
(paths masked), SWF tag-name sequence with per-tag payload sizes, SHA-256 of
the normalized link-report, plus SHA-256 of a normalized -dump-config file
when the case produces one. Writes case.json + sources into a staging dir.
Only the standard library is used.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import zlib
import sys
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


HELLO_AS = """package {
public class Hello {
    public function Hello() {}
    public function run():String { return "hi"; }
}
}
"""

HELLO_DEFINE_AS = """package {
public class HelloDefine {
    public function HelloDefine() {}
    public function run():String {
        var s:String = "none";
        CONFIG::mode;
        return s;
    }
}
}
"""

TAG_NAMES = {
    0: "End", 1: "ShowFrame", 2: "DefineShape", 4: "PlaceObject",
    5: "RemoveObject", 6: "DefineBits", 7: "DefineButton", 8: "JPEGTables",
    9: "SetBackgroundColor", 10: "DefineFont", 11: "DefineText",
    12: "DoAction", 13: "DefineFontInfo", 14: "DefineSound",
    17: "DefineButtonSound", 18: "SoundStreamHead", 19: "SoundStreamBlock",
    20: "DefineBitsLossless", 21: "DefineBitsJPEG2", 22: "DefineShape2",
    24: "Protect", 26: "PlaceObject2", 28: "RemoveObject2",
    32: "DefineShape3", 33: "DefineText2", 34: "DefineButton2",
    35: "DefineBitsJPEG3", 36: "DefineBitsLossless2", 37: "DefineEditText",
    39: "DefineSprite", 41: "ProductInfo", 43: "FrameLabel",
    45: "SoundStreamHead2", 46: "DefineMorphShape", 48: "FileAttributes",
    49: "PlaceObject3", 56: "ExportAssets", 57: "ImportAssets",
    58: "EnableDebugger", 59: "DoInitAction", 60: "DefineVideoStream",
    61: "VideoFrame", 62: "DefineFontInfo2", 63: "EnableDebugger2",
    64: "EnableDebugger2b", 65: "ScriptLimits", 66: "SetTabIndex",
    69: "FileAttributes69", 70: "PlaceObject4", 71: "ImportAssets2",
    72: "DoABC2?", 73: "DefineFontAlignZones", 74: "CSMTextSettings",
    75: "DefineFont3", 76: "SymbolClass", 77: "Metadata",
    78: "DefineScalingGrid", 82: "DoABC", 83: "DefineShape4",
    84: "DefineMorphShape2", 86: "DefineSceneAndFrameLabelData",
    87: "DefineBinaryData", 88: "DefineFontName", 89: "StartSound2",
    90: "DefineBitsJPEG4", 91: "DefineFont4",
}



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
    # -benchmark prints timings and memory usage; mask them so fingerprints
    # stay stable.
    text = re.sub(r"\b\d+ms\b", "<N>ms", text)
    text = re.sub(r"\b\d+\.\d+ seconds\b", "<N> seconds", text)
    text = re.sub(r"(?m)^Total time:.*$", "Total time: <T>", text)
    text = re.sub(r"Peak memory usage: .*\n", "Peak memory usage: <MEM>\n",
                  text)
    lines = [ln.rstrip() for ln in text.split("\n")
             if not ln.startswith("Picked up ")]
    s = "\n".join(lines)
    while s.endswith("\n\n"):
        s = s[:-1]
    if s and not s.endswith("\n"):
        s += "\n"
    return mask_diag_shape(s)


def mask_locale_swc_owner(text: str) -> str:
    # The SWC owning a locale bundle is a per-run lottery of the reference
    # compiler (identical <file mod> across candidate rb SWCs; fresh runs
    # on identical inputs flip attribution). Mask the SWC basename, keep
    # locale + bundle filename + def identity. Mirrors the Rust harness.
    return re.sub(r"/[^/\s\"]+\.swc\$locale/", "/<RB>.swc$locale/", text)


def canon_link_report(text: str, work: str, flex: str, ws: str,
                      mask_size: bool = False,
                      mask_link_sizes: bool = False) -> str:
    text = mask_locale_swc_owner(text)
    out: list[str] = []
    run: list[str] = []
    if mask_link_sizes:
        # `link_sizes_masked` cases: Debug-mode masking (both attrs).
        # Takes precedence over the names-only size mask, mirroring
        # Rust `size_mode_for` (declared flag selects Debug first).
        text = re.sub(r'size="\d+"', 'size="<SIZE>"', text)
        text = re.sub(r'optimizedsize="\d+"', 'optimizedsize="<SIZE>"', text)
    elif mask_size:
        # Debug compilations embed the absolute source path, so script
        # byte sizes vary with the workdir path length; mask them.
        text = re.sub(r' size="\d+"', ' size="<N>"', text)
    out: list[str] = []
    run: list[str] = []

    def element_kind(line: str):
        t = line.lstrip()
        if not t.rstrip().endswith("/>"):
            return None
        for k in ("def", "pre", "dep", "ext", "missing"):
            if t.startswith(f"<{k} ") or t.startswith(f"<{k}/>"):
                return k
        return None

    def flush() -> None:
        run.sort()
        out.extend(run)
        run.clear()

    run_kind = None
    text = norm(text, work, flex, ws).replace('="<WORKDIR>/', '="')
    for line in mask_gen_names(text).split("\n"):
        kind = element_kind(line)
        if kind is not None and kind == run_kind:
            run.append(line)
        elif kind is not None:
            flush()
            run_kind = kind
            run.append(line)
        else:
            flush()
            run_kind = None
            out.append(line)
    flush()
    s = "\n".join(out)
    spans = [(m.start(), m.end())
             for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
    if len(spans) >= 2:
        blocks = sorted(s[a:b] for a, b in spans)
        o, prev = "", 0
        for (a, b), blk in zip(spans, blocks):
            o += s[prev:a] + blk
            prev = b
        s = o + s[prev:]
    return s


def swf_tags(path: Path) -> list[list]:
    data = path.read_bytes()
    if len(data) < 8 or data[0:1] not in (b"F", b"C", b"Z"):
        # Not a SWF at all (e.g. a projector concatenation): record the
        # kind only, never the size (sizes of such blobs are unstable).
        return [["NotSWF"]]
    body = data[8:]
    if data[0:1] == b"C":
        body = zlib.decompress(body)
    elif data[0:1] == b"Z":
        import lzma  # noqa: PLC0415 (SWF LZMA variant; stdlib)

        body = lzma.decompress(body[4:])
    nbits = body[0] >> 3
    rect_bytes = (5 + 4 * nbits + 7) // 8
    pos = rect_bytes + 4
    tags: list[list] = []
    while pos + 2 <= len(body):
        (hdr,) = struct.unpack("<H", body[pos:pos + 2])
        pos += 2
        code = hdr >> 6
        length = hdr & 0x3F
        if length == 0x3F:
            (length,) = struct.unpack("<I", body[pos:pos + 4])
            pos += 4
        tags.append([TAG_NAMES.get(code, f"Tag{code}"), length])
        pos += length
        if code == 0:
            break
    return tags


def write_case(root: Path, cid: str, files: dict[str, str | bytes],
               extra_args: list[str], note: str = "",
               main: str | None = "Hello.as", bare: bool = False,
               names_only: bool = False) -> None:
    d = root / cid
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        dest = d / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(text, bytes):
            dest.write_bytes(text)
        else:
            dest.write_text(text, encoding="utf-8")
    meta = {"id": cid, "main": main, "extra_args": extra_args, "note": note,
            "bare": bare}
    if names_only:
        meta["tags"] = "names"
    (d / "case.json").write_text(json.dumps(meta, indent=1) + "\n",
                                 encoding="utf-8")


def default_command(meta: dict) -> list[str]:
    if meta.get("bare"):
        cmd = ["mxmlc"]
    else:
        cmd = ["mxmlc", "-link-report=link-report.xml", "-output=output.swf"]
    cmd += list(meta.get("extra_args", []))
    if meta.get("main"):
        cmd.append(meta["main"])
    return cmd


def compile_case(case_dir: Path, work: Path, flex_home: str,
                 timeout_s: int = 300) -> dict:
    meta = json.loads((case_dir / "case.json").read_text(encoding="utf-8"))
    work.mkdir(parents=True, exist_ok=True)
    for p in work.iterdir():
        if p.is_dir() and not p.is_symlink():
            shutil.rmtree(p)
        else:
            p.unlink()
    for src in case_dir.iterdir():
        if src.name in ("expect.json", "case.json"):
            continue
        dst = work / src.name
        if src.is_dir() and not src.is_symlink():
            shutil.copytree(src, dst)
        elif not src.is_dir():
            shutil.copy2(src, dst)
    main = meta.get("main")
    env = dict(os.environ)
    env["FLEX_HOME"] = flex_home
    env["PLAYERGLOBAL_HOME"] = flex_home + "/frameworks/libs/player"
    env.pop("DISPLAY", None)
    env["JAVA_TOOL_OPTIONS"] = "-Djava.awt.headless=true"
    cmd = [flex_home + "/bin/mxmlc"]
    if not meta.get("bare"):
        cmd += ["-link-report=link-report.xml", "-output=output.swf"]
    cmd += list(meta.get("extra_args", []))
    if main:
        cmd.append(main)
    try:
        proc = subprocess.run(cmd, cwd=work, env=env,
                              stdin=subprocess.DEVNULL, capture_output=True,
                              timeout=timeout_s)
        rc = proc.returncode
        out = proc.stdout.decode(errors="replace")
        err = proc.stderr.decode(errors="replace")
    except subprocess.TimeoutExpired:
        rc, out, err = 124, "", "<TIMEOUT>\n"
    ws = str(Path(__file__).resolve().parents[4])
    stdout_n = mask_gen_names(norm(out, str(work), flex_home, ws))
    stderr_n = mask_gen_names(norm(err, str(work), flex_home, ws))
    # NOTE: -compiler.debug SWFs embed the absolute source path, so tag
    # payload sizes (and link-report size attributes) depend on the workdir
    # path length. Every repo entry point (greedy.py, rebless.sh) therefore
    # fingerprints in a fixed-length workdir; see fabricated-cli-config.md.
    # Cases whose outputs are random per run (resource-module class names)
    # additionally set "tags": "names" in case.json to store tag names only.
    if meta.get("tags") == "names":
        keep_names = True
    else:
        keep_names = False
    lr = work / "link-report.xml"
    if not lr.exists():
        cands = sorted(work.glob("*-report.xml"))
        lr = cands[0] if cands else lr
    mask_size = meta.get("tags") == "names"
    # Per-case canon flag declared in the stored expect.json.
    mask_link_sizes = False
    existing = case_dir / "expect.json"
    if existing.exists():
        mask_link_sizes = bool(json.loads(existing.read_text()).get("link_sizes_masked"))
    if lr.exists():
        canon = canon_link_report(lr.read_text(errors="replace"),
                                  str(work), flex_home, ws, mask_size,
                                  mask_link_sizes)
        lr_sha = hashlib.sha256(canon.encode()).hexdigest()
    else:
        lr_sha = "NONE"
    swf = work / "output.swf"
    cands: list[Path] = []
    if swf.exists():
        cands = [swf]
    else:
        # -output into a subdir, or a .swc name that still holds a SWF.
        cands = sorted(work.rglob("*.swf")) + sorted(work.glob("*.swc"))
    tags: list[list] = []
    hashes: list = []
    if cands:
        try:
            tags = swf_tags(cands[0])
        except Exception as exc:  # keep fingerprinting even on odd bytes
            tags = [["ParseError", type(exc).__name__]]
        else:
            hashes = swf_abc_sha256(cands[0])
        if keep_names:
            tags = [[t[0]] for t in tags]
    dump_sha = "NONE"
    dump = work / "dump.xml"
    if dump.exists():
        dump_sha = hashlib.sha256(
            norm(dump.read_text(errors="replace"),
                 str(work), flex_home, ws).encode()).hexdigest()
    fp = {"command": default_command(meta), "exit": rc,
          "stdout": stdout_n, "stderr": stderr_n, "swf_tags": tags,
          "swf_abc_sha256": hashes,
          "link_report_sha256": lr_sha, "dump_sha256": dump_sha}
    if mask_link_sizes:
        fp["link_sizes_masked"] = True
    return fp
