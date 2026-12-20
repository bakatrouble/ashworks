"""Compile all candidates under JaCoCo and record fingerprints (stdlib only)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import argparse
import concurrent.futures as futures
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import zlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from common import main_class_name  # noqa: E402

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "gen_shared"))
from abc_canon import NotSwfError, swf_doabc_sha256 as _swf_doabc_sha256  # noqa: E402


def swf_abc_sha256(path: pathlib.Path) -> list:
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


FLEX_HOME = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
REPO = pathlib.Path(__file__).resolve().parents[4]
WRAP = REPO / "tests" / "coverage" / "mxmlc-jacoco.sh"
JAVA_COV = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
JACOCO_AGENT = os.environ.get(
    "JACOCO_AGENT", os.path.expanduser("~/tmp/coverage/jacoco-0.8.16/lib/jacocoagent.jar"))

TAG_NAMES = {
    0: "End", 1: "ShowFrame", 2: "DefineShape", 4: "PlaceObject", 5: "RemoveObject",
    6: "DefineBits", 8: "JPEGTables", 9: "SetBackgroundColor", 11: "DefineText",
    12: "DoAction", 14: "DefineSound", 19: "SoundStreamHead", 20: "DefineBitsLossless",
    21: "DefineBitsJPEG2", 22: "DefineShape2", 24: "Protect", 26: "PlaceObject2",
    32: "DefineShape3", 33: "DefineText2", 34: "DefineButton2", 35: "DefineBitsJPEG3",
    36: "DefineBitsLossless2", 37: "DefineEditText", 39: "DefineSprite", 43: "FrameLabel",
    45: "SoundStreamHead2", 46: "DefineMorphShape", 48: "DefineFontName",
    56: "ExportAssets", 57: "ImportAssets", 59: "DefineFontInfo", 60: "DefineSoundV",
    69: "FileAttributes", 70: "PlaceObject3", 71: "ImportAssets2", 72: "DoInitAction",
    73: "DefineVideoStream", 74: "VideoFrame", 75: "DefineFontInfo2", 76: "DebugID",
    77: "EnableDebugger", 78: "ScriptLimits", 79: "SetTabIndex", 82: "DoABC",
    83: "DefineShape4", 84: "DefineMorphShape2", 86: "SceneFrameData",
    87: "DefineBinaryData", 88: "StartSound2", 91: "DefineFont4",
}


def norm(text: str, work: str, flex: str, ws: str) -> str:
    text = text.replace("\r\n", "\n")
    text = text.replace(flex, "<FLEX_HOME>").replace(work, "<WORKDIR>").replace(ws, "<WORKSPACE>")
    text = re.sub(r'mod="-?\d+"', 'mod="<MOD>"', text)
    text = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", text)
    lines = [ln.rstrip() for ln in text.split("\n")]
    s = "\n".join(lines)
    while s.endswith("\n\n"):
        s = s[:-1]
    if s and not s.endswith("\n"):
        s += "\n"
    return s


def canon_lines(text: str, work: str, flex: str, ws: str) -> str:
    """norm() plus order-canonicalization: diagnostics that span files
    (e.g. circular inheritance, one error per file) are emitted in JVM
    hash order, so sort when every block is an error header."""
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


def canon(text: str, work: str, flex: str, ws: str, mask_sizes: bool = False) -> str:
    s = mask_locale_swc_owner(mask_gen_names(norm(text, work, flex, ws)))
    s = s.replace('="<WORKDIR>/', '="')
    if mask_sizes:
        # -debug builds embed volatile bytes that shift ABC size attributes.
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
    spans = [(m.start(), m.end()) for m in re.finditer(r"<script(?=[\s>]).*?</script>", s, re.S)]
    if len(spans) >= 2:
        blocks = sorted(s[a:b] for a, b in spans)
        o, prev = "", 0
        for (a, b), blk in zip(spans, blocks):
            o += s[prev:a] + blk
            prev = b
        s = o + s[prev:]
    return s


def swf_tags(path: pathlib.Path) -> tuple[list, int | None]:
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


def one(cid: str, cand_dir: pathlib.Path, work_root: pathlib.Path,
        exec_root: pathlib.Path, ws: str, flags: dict) -> dict:
    work = work_root / cid
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    for item in cand_dir.iterdir():
        if item.name == "manifest.txt":
            continue
        dest = work / item.name
        if item.is_dir():
            shutil.copytree(item, dest)
        else:
            shutil.copy(item, dest)
    main = f"{main_class_name(cid)}.as"
    exe = exec_root / f"{cid}.exec"
    if exe.exists():
        exe.unlink()
    cmd = ["bash", str(WRAP), str(exe),
           f"-link-report={work}/link-report.xml",
           f"-output={work}/output.swf",
           *flags[cid], main]
    env = dict(os.environ, FLEX_HOME=FLEX_HOME,
               PLAYERGLOBAL_HOME=FLEX_HOME + "/frameworks/libs/player",
               JAVA_COV=JAVA_COV, JACOCO_AGENT=JACOCO_AGENT)
    try:
        pr = subprocess.run(cmd, cwd=work, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, timeout=300, env=env)
        rc, so, se = pr.returncode, pr.stdout, pr.stderr
    except subprocess.TimeoutExpired as ex:
        rc = 124
        so = ex.stdout.decode() if isinstance(ex.stdout, bytes) else (ex.stdout or "")
        se = (ex.stderr.decode() if isinstance(ex.stderr, bytes) else (ex.stderr or "")) + "\n[TIMEOUT]"
    so_n = canon_lines(so, str(work), FLEX_HOME, ws)
    se_n = canon_lines(se, str(work), FLEX_HOME, ws)
    tags, nbytes = swf_tags(work / "output.swf")
    hashes = swf_abc_sha256(work / "output.swf")
    link = work / "link-report.xml"
    volatile = "-debug=true" in flags[cid]
    if link.exists():
        lsha = hashlib.sha256(canon(link.read_text(errors="replace"), str(work), FLEX_HOME, ws,
                                     mask_sizes=volatile).encode()).hexdigest()
    else:
        lsha = None
    return {"id": cid, "command": cmd[2:], "exit": rc, "stdout_norm": so_n,
            "stderr_norm": se_n, "swf_tags": tags, "swf_abc_sha256": hashes,
            "swf_bytes": nbytes,
            "link_report_sha256": lsha,
            "stdout_norm_sha256": hashlib.sha256(so_n.encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(se_n.encode()).hexdigest()}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidates", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--exec-dir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=6)
    args = ap.parse_args()
    cand_root = pathlib.Path(args.candidates)
    work_root = pathlib.Path(args.work)
    exec_root = pathlib.Path(args.exec_dir)
    work_root.mkdir(parents=True, exist_ok=True)
    exec_root.mkdir(parents=True, exist_ok=True)
    ws = str(pathlib.Path(__file__).resolve().parents[4])
    manifest = (cand_root / "manifest.txt").read_text().split()
    flagmap: dict[str, list] = {}
    # Rebuild flags deterministically without re-emitting files.
    for cid in manifest:
        if cid.startswith("as3-v-config-"):
            i = int(cid.rsplit("-", 1)[1])
            flagmap[cid] = ["-target-player=10.2", "-use-network=false",
                            "-define=CONFIG::DEBUG," + ("true" if i % 2 == 0 else "false"),
                            "-define=CONFIG::RELEASE," + ("false" if i % 2 == 0 else "true"),
                            "-define=CONFIG::NAME,'\"hi%d\"'" % i]
        elif cid.startswith("as3-w-configx-"):
            flagmap[cid] = ["-target-player=10.2", "-use-network=false",
                            "-define=CONFIG::A,true", "-define=CONFIG::B,false",
                            "-define=CONFIG::V,'\"x\"'"]
        elif cid.startswith("as3-y-dbg-"):
            flagmap[cid] = ["-target-player=10.2", "-use-network=false", "-debug=true"]
        elif cid.startswith("as3-y-doc"):
            flagmap[cid] = ["-target-player=10.2", "-use-network=false",
                            "-debug=true", "-compiler.doc=true"]
        elif cid.startswith("as3-y-strictx-"):
            flagmap[cid] = ["-target-player=10.2", "-use-network=false", "-strict=false"]
        else:
            flagmap[cid] = ["-target-player=10.2", "-use-network=false"]
    fps: list[dict] = []
    with futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futs = {pool.submit(one, cid, cand_root / cid, work_root, exec_root, ws, flagmap): cid
                for cid in manifest}
        for fut in futures.as_completed(futs):
            cid = futs[fut]
            try:
                fps.append(fut.result())
            except Exception as ex:  # keep going; record failure
                fps.append({"id": cid, "command": [], "exit": 125, "stdout_norm": "",
                            "stderr_norm": f"harness error: {ex}\n", "swf_tags": [],
                            "swf_abc_sha256": [],
                            "swf_bytes": None, "link_report_sha256": None,
                            "stdout_norm_sha256": "", "stderr_norm_sha256": ""})
            print(f"compiled {len(fps)}/{len(manifest)}", flush=True)
    fps.sort(key=lambda f: manifest.index(f["id"]))
    pathlib.Path(args.out).write_text(json.dumps(fps, indent=1) + "\n")
    ok = sum(1 for f in fps if (f["id"].split("-")[1] in ("v", "w", "y") and f["exit"] == 0)
             or (f["id"].split("-")[1] in ("i", "x", "z") and (f["exit"] != 0 or "Warning" in f["stderr_norm"])))
    print(f"fingerprinted {len(fps)} cases, {ok} behave as intended")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
