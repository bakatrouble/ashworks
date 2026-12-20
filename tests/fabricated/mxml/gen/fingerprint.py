#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Compile one fabricated mxml case with the reference mxmlc and fingerprint it.

Fingerprint (no SWF bytes stored): exit code, normalized stdout/stderr
(paths masked), SWF tag-name sequence with per-tag payload sizes, SHA-256 of
the normalized link-report. Writes expect.json into the case dir.

Usage: uv run --script fingerprint.py --case <dir> --work <dir> [--flex-home P]
Only the standard library is used.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import sys
import subprocess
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


def norm(text: str, work: str, flex: str, ws: str) -> str:
    text = text.replace("\r\n", "\n")
    text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>").replace(ws, "<WORKSPACE>")
    text = re.sub(r'mod="-?\d+"', 'mod="<MOD>"', text)
    text = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", text)
    lines = [ln.rstrip() for ln in text.split("\n")
             if not ln.startswith("Picked up ")]
    s = "\n".join(lines)
    while s.endswith("\n\n"):
        s = s[:-1]
    if s and not s.endswith("\n"):
        s += "\n"
    return s


def mask_locale_swc_owner(text: str) -> str:
    # The SWC owning a locale bundle is a per-run lottery of the reference
    # compiler (identical <file mod> across candidate rb SWCs; fresh runs
    # on identical inputs flip attribution). Mask the SWC basename, keep
    # locale + bundle filename + def identity. Mirrors the Rust harness.
    return re.sub(r"/[^/\s\"]+\.swc\$locale/", "/<RB>.swc$locale/", text)


def canon_link_report(text: str, work: str, flex: str, ws: str,
                      mask_sizes: bool = False) -> str:
    if mask_sizes:
        # `link_sizes_masked` cases: Debug-mode masking (Rust SizeMode::Debug).
        text = re.sub(r'size="\d+"', 'size="<SIZE>"', text)
        text = re.sub(r'optimizedsize="\d+"', 'optimizedsize="<SIZE>"', text)
    text = mask_locale_swc_owner(text)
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
    for line in mask_gen_names(norm(text, work, flex, ws)).split("\n"):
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
    spans = [(m.start(), m.end()) for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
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
        return [["NotSWF", len(data)]]
    (nbits_body_len,) = struct.unpack("<I", data[4:8])
    _ = nbits_body_len
    body = data[8:]
    if data[0:1] == b"C":
        body = zlib.decompress(body)
    elif data[0:1] == b"Z":
        import lzma  # noqa: PLC0415  (SWF LZMA variant; stdlib)

        body = lzma.decompress(body[4:])
    # RECT: 5 bits nbits then 4*nbits bits; byte-align.
    nbits = body[0] >> 3
    rect_bytes = (5 + 4 * nbits + 7) // 8
    pos = rect_bytes + 4  # RECT + frameRate(2) + frameCount(2)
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


def compile_case(
    case_dir: Path, work: Path, flex_home: str, timeout_s: int = 300
) -> dict:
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
    main = meta["main"]
    env = dict(os.environ)
    env["FLEX_HOME"] = flex_home
    env["PLAYERGLOBAL_HOME"] = flex_home + "/frameworks/libs/player"
    # Image transcoding touches AWT: never let a stray DISPLAY break the run.
    env.pop("DISPLAY", None)
    env["JAVA_TOOL_OPTIONS"] = "-Djava.awt.headless=true"
    cmd = [flex_home + "/bin/mxmlc", "-link-report=link-report.xml", "-output=output.swf"]
    cmd += list(meta.get("extra_args", []))
    cmd += [main]
    try:
        proc = subprocess.run(
            cmd, cwd=work, env=env, stdin=subprocess.DEVNULL,
            capture_output=True, timeout=timeout_s,
        )
        rc = proc.returncode
        out = proc.stdout.decode(errors="replace")
        err = proc.stderr.decode(errors="replace")
    except subprocess.TimeoutExpired:
        rc, out, err = 124, "", "<TIMEOUT>\n"
    ws = str(Path(__file__).resolve().parents[4])
    stdout_n = mask_gen_names(norm(out, str(work), flex_home, ws))
    stderr_n = mask_gen_names(norm(err, str(work), flex_home, ws))
    # Per-case canon flag declared in the stored expect.json survives a
    # re-bless (selects the size-masked link digest variant).
    mask_sizes = False
    existing = case_dir / "expect.json"
    if existing.exists():
        mask_sizes = bool(json.loads(existing.read_text()).get("link_sizes_masked"))
    lr = work / "link-report.xml"
    if lr.exists():
        canon = canon_link_report(lr.read_text(errors="replace"), str(work), flex_home, ws,
                                  mask_sizes)
        lr_sha = hashlib.sha256(canon.encode()).hexdigest()
    else:
        lr_sha = "NONE"
    swf = work / "output.swf"
    tags: list[list] = []
    hashes: list = []
    if swf.exists():
        try:
            tags = swf_tags(swf)
        except Exception as exc:  # keep fingerprinting even on odd bytes
            tags = [["ParseError", 0, type(exc).__name__]]
        else:
            hashes = swf_abc_sha256(swf)
    fp = {
        "command": cmd,
        "exit": rc,
        "stdout": stdout_n,
        "stderr": stderr_n,
        "swf_tags": tags,
        "swf_abc_sha256": hashes,
        "link_report_sha256": lr_sha,
    }
    if mask_sizes:
        fp["link_sizes_masked"] = True
    return fp


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--case", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--flex-home", default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    ap.add_argument("--write", action="store_true", help="write expect.json into the case dir")
    args = ap.parse_args()
    fp = compile_case(Path(args.case), Path(args.work), args.flex_home)
    fp["command"] = ["mxmlc", "-link-report=link-report.xml", "-output=output.swf"]
    fp["command"] += list(json.loads((Path(args.case) / "case.json").read_text())["extra_args"])
    fp["command"] += [json.loads((Path(args.case) / "case.json").read_text())["main"]]
    if args.write:
        (Path(args.case) / "expect.json").write_text(json.dumps(fp, indent=1) + "\n", encoding="utf-8")
    print(json.dumps({"exit": fp["exit"], "tags": len(fp["swf_tags"]), "link": fp["link_report_sha256"][:12]}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
