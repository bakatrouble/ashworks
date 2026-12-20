#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Shared helpers for the fabricated mutation corpus.

Fingerprint (no SWF bytes stored): exit code, normalized stdout/stderr
(paths masked), SWF tag-name sequence with per-tag payload sizes, SHA-256 of
the normalized link-report. Only the standard library is used.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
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


ROOT = Path(__file__).resolve().parents[4]
FLEX_HOME_DEFAULT = os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin")
WRAP = ROOT / "tests/coverage/mxmlc-jacoco.sh"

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
    text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>")
    text = text.replace(ws, "<WORKSPACE>")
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
        return [["NotSWF", len(data)]]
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


def clear_dir(work: Path) -> None:
    work.mkdir(parents=True, exist_ok=True)
    for p in work.iterdir():
        if p.is_dir() and not p.is_symlink():
            shutil.rmtree(p)
        else:
            p.unlink()


def run_compile(work: Path, meta: dict, flex_home: str, timeout_s: int,
                exec_dest: str | None, mask_link_sizes: bool = False) -> dict:
    if exec_dest is not None:
        cmd = ["bash", str(WRAP), exec_dest, "-link-report=link-report.xml",
               "-output=output.swf"]
    else:
        cmd = [flex_home + "/bin/mxmlc", "-link-report=link-report.xml",
               "-output=output.swf"]
        env_java = dict(os.environ)
    cmd += list(meta.get("extra_args", []))
    cmd += [meta["main"]]
    env = dict(os.environ)
    env["FLEX_HOME"] = flex_home
    env["PLAYERGLOBAL_HOME"] = flex_home + "/frameworks/libs/player"
    env.pop("DISPLAY", None)
    if exec_dest is None:
        env_java = env
        env_java["JAVA_TOOL_OPTIONS"] = "-Djava.awt.headless=true"
        env = env_java
    else:
        env["JACOCO_AGENT"] = os.environ.get(
            "JACOCO_AGENT",
            os.path.expanduser("~/tmp/coverage/jacoco-0.8.16/lib/jacocoagent.jar"))
        env["JAVA_COV"] = os.environ.get(
            "JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
    try:
        proc = subprocess.run(cmd, cwd=work, env=env, stdin=subprocess.DEVNULL,
                              capture_output=True, timeout=timeout_s)
        rc = proc.returncode
        out = proc.stdout.decode(errors="replace")
        err = proc.stderr.decode(errors="replace")
    except subprocess.TimeoutExpired:
        rc, out, err = 124, "", "<TIMEOUT>\n"
    ws = str(ROOT)
    stdout_n = mask_gen_names(norm(out, str(work), flex_home, ws))
    stderr_n = mask_gen_names(norm(err, str(work), flex_home, ws))
    lr = work / "link-report.xml"
    if lr.exists():
        canon = canon_link_report(lr.read_text(errors="replace"),
                                  str(work), flex_home, ws, mask_link_sizes)
        lr_sha = hashlib.sha256(canon.encode()).hexdigest()
    else:
        lr_sha = "NONE"
    swf = work / "output.swf"
    tags: list[list] = []
    hashes: list = []
    if swf.exists():
        try:
            tags = swf_tags(swf)
        except Exception as exc:
            tags = [["ParseError", 0, type(exc).__name__]]
        else:
            hashes = swf_abc_sha256(swf)
    return {"exit": rc, "stdout": stdout_n, "stderr": stderr_n,
            "swf_tags": tags, "swf_abc_sha256": hashes,
            "link_report_sha256": lr_sha}


A1 = """package {
public class CLASS {
    public function CLASS() {}
    public function run():String { return "hi"; }
    private var count:int = 0;
    public function add(a:int, b:int = 2, ...rest):int {
        var s:String = "a\\tb\\nc";
        if (a > 0) { count += a; } else { count -= 1; }
        for (var i:int = 0; i < 3; i++) { count += i; }
        return count + b;
    }
}
}
"""

A2 = """package {
import flash.utils.getTimer;
/* block comment */
[Bindable]
public class CLASS {
    public namespace NS1;
    private var rx:RegExp = /fo+(bar)?/gi;
    private var doc:XML = <root><item id="1">text</item></root>;
    [Inspectable(defaultValue="x")]
    public var name:String = "caf\\u00e9";
    public function CLASS() { super(); }
    public function go(input:String):XMLList {
        var out:XMLList = doc..item.(@id == "1");
        try { return out; } catch (e:Error) { trace(getTimer()); return null; }
        finally { trace("done"); }
        return null;
    }
}
}
"""

M1 = """<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
<fx:Script><![CDATA[
import mx.controls.Alert;
[Bindable]
public var title:String = "hi";
public function go():String {
    var n:int = 1 + 2;
    return title + n;
}
]]></fx:Script>
<fx:Declarations><fx:String id="who">world</fx:String></fx:Declarations>
<s:VGroup><s:Button id="b" label="Go {who}" click="go()"/><s:Label text="{title} {who}"/></s:VGroup>
</s:Application>
"""

WARN_SEED = """package {
public class CLASS {
    public function run():String {
        var x:int = 1;
        if (x = 2) { x += 1; }
        var y:* = undefined;
        if (x == y) { return null; }
        {}
        return "v" + x;
    }
}
}
"""


def cid_to_class(cid: str) -> str:
    return "".join(p.capitalize() for p in re.split(r"[^A-Za-z0-9]+", cid) if p)


def corpus_seeds(kind: str, limit: int, max_bytes: int) -> list[tuple[str, str, str]]:
    """Small blessed-corpus sources: (label, filename, text). Deterministic."""
    rows: list[tuple[str, str, str]] = []
    src_root = ROOT / "apache-flex-sdk-4.16.1-src"
    for line in (ROOT / "tests/corpus.tsv").read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 4:
            continue
        rel = parts[3].strip()
        if kind == "as" and not rel.endswith(".as"):
            continue
        if kind == "mxml" and not rel.endswith(".mxml"):
            continue
        p = src_root / rel
        try:
            if p.stat().st_size > max_bytes:
                continue
            text = p.read_text(encoding="utf-8", errors="strict")
        except (OSError, ValueError, UnicodeError):
            continue
        if kind == "as" and not re.search(r"package\s*\{", text):
            continue
        rows.append((parts[0], p.name, text))
        if len(rows) >= limit:
            break
    return rows


def fab_seeds() -> list[tuple[str, str, str]]:
    """A couple of small sibling-agent inputs as mutation seeds."""
    out: list[tuple[str, str, str]] = []
    for pat in ("as3/cases/*/*.as", "mxml/cases/*/Main.mxml"):
        for p in sorted((ROOT / "tests/fabricated").glob(pat)):
            try:
                if p.stat().st_size > 3000:
                    continue
                t = p.read_text(encoding="utf-8", errors="strict")
            except (OSError, ValueError, UnicodeError):
                continue
            if p.suffix == ".as" and not re.search(r"package\s*\{", t):
                continue
            out.append((f"fab-{p.parent.name}", p.name, t))
            if len(out) >= 4:
                return out
    return out


def as_filename(cid: str, text: str, fallback: str) -> str:
    m = re.search(r"public\s+(?:dynamic\s+|final\s+)?(?:class|interface)\s+([A-Za-z0-9_]+)",
                  text)
    if m:
        return m.group(1) + ".as"
    return fallback




def diag_sig(stderr_norm: str, exit_code: int) -> str:
    """One line per distinct diagnostic text: exit + Error/Warning lines."""
    kept = [ln for ln in stderr_norm.split("\n")
            if "Error" in ln or "Warning" in ln or "error" in ln.lower()
            and ln.strip()]
    return f"exit={exit_code}\n" + "\n".join(kept[:12])


def sibling_stderrs() -> set[str]:
    """Normalized stderr texts already kept by sibling fabrication agents."""
    texts: set[str] = set()
    fab = ROOT / "tests/fabricated"
    for fp in sorted(fab.glob("*/cases/*/fingerprint.json")):
        try:
            d = json.loads(fp.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        for key in ("stderr_norm", "stderr"):
            if isinstance(d.get(key), str):
                texts.add(d[key])
    for fp in sorted(fab.glob("*/cases/*/expect.json")):
        try:
            d = json.loads(fp.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        for key in ("stderr_norm", "stderr"):
            if isinstance(d.get(key), str):
                texts.add(d[key])
    return texts
