"""Compile all link-swc candidates under JaCoCo and record fingerprints."""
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
import shutil
import subprocess
import sys
import zipfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from common import (FLEX_HOME, JACOCO_AGENT, JAVA_COV, REPO, canon_catalog,  # noqa: E402
                    canon_lines, canon_link, masked_swf_digest, swf_abc_sha256,
                    swf_tags)

MWRAP = REPO / "tests" / "coverage" / "mxmlc-jacoco.sh"
CWRAP = pathlib.Path(__file__).resolve().parent / "compc-jacoco.sh"


def swc_info(out: pathlib.Path, sort_scripts: bool = False) -> tuple[list, str | None, int | None]:
    if out.is_dir():
        cat = out / "catalog.xml"
        entries = sorted([{"name": str(p.relative_to(out)),
                           "size": p.stat().st_size}
                          for p in out.rglob("*") if p.is_file()],
                         key=lambda e: e["name"])
        total = sum(e["size"] for e in entries)
        sha = (hashlib.sha256(canon_catalog(
            cat.read_text(errors="replace"), sort_scripts).encode()).hexdigest()
            if cat.exists() else None)
        return (entries, sha, total)
    try:
        raw = out.read_bytes()
    except FileNotFoundError:
        return ([], None, None)
    try:
        zin = zipfile.ZipFile(pathlib.Path(str(out)))
        entries = sorted([{"name": n, "size": zin.getinfo(n).file_size}
                          for n in zin.namelist()], key=lambda e: e["name"])
        cat = zin.read("catalog.xml").decode(errors="replace") if \
            "catalog.xml" in zin.namelist() else None
    except zipfile.BadZipFile:
        return ([{"name": "BadZip", "size": len(raw)}], None, len(raw))
    sha = hashlib.sha256(canon_catalog(cat, sort_scripts).encode()).hexdigest() if cat else None
    return (entries, sha, len(raw))


def swc_masked_digests(out: pathlib.Path) -> dict:
    """Masked decompressed-body digests (SWC-MASKED-BODY) per `.swf`
    entry of a compc output (directory tree or packaged archive).
    Unparseable entries are omitted (comparator falls back to size)."""
    digests = {}
    if out.is_dir():
        for p in sorted(out.rglob("*.swf")):
            d = masked_swf_digest(p.read_bytes())
            if d:
                digests[str(p.relative_to(out)).replace("\\", "/")] = d
        return digests
    try:
        zin = zipfile.ZipFile(out)
    except (zipfile.BadZipFile, FileNotFoundError):
        return {}
    for n in zin.namelist():
        if n.endswith(".swf"):
            d = masked_swf_digest(zin.read(n))
            if d:
                digests[n] = d
    return digests


def one(cid: str, cand: dict, cand_dir: pathlib.Path, work_root: pathlib.Path,
        exec_root: pathlib.Path, ws: str) -> dict:
    work = work_root / cid
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(cand_dir, work)
    exe = exec_root / f"{cid}.exec"
    if exe.exists():
        exe.unlink()
    tool, argv, main, opts = cand["tool"], cand["argv"], cand["main"], cand.get("opts", {})
    env = dict(os.environ, FLEX_HOME=FLEX_HOME,
               PLAYERGLOBAL_HOME=FLEX_HOME + "/frameworks/libs/player",
               JAVA_COV=JAVA_COV, JACOCO_AGENT=JACOCO_AGENT)
    env.pop("DISPLAY", None)
    if tool == "compc":
        cmd = ["bash", str(CWRAP), str(exe), *argv]
        disp_cmd = ["compc", *argv]
    else:
        lr = [] if opts.get("noreport") else [f"-link-report={work}/link-report.xml"]
        cmd = ["bash", str(MWRAP), str(exe), *lr,
               f"-output={work}/output.swf", *argv, main]
        disp_cmd = ["mxmlc", *argv, main]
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
    fp: dict = {"id": cid, "tool": tool, "command": disp_cmd, "exit": rc,
                "stdout_norm": so_n, "stderr_norm": se_n,
                "stdout_norm_sha256": hashlib.sha256(so_n.encode()).hexdigest(),
                "stderr_norm_sha256": hashlib.sha256(se_n.encode()).hexdigest()}
    if tool == "compc":
        outp = work / opts.get("out", "out.swc")
        entries, sha, total = swc_info(outp)
        fp.update({"swc_entries": entries, "catalog_sha256": sha,
                   "swc_bytes": total})
    else:
        tags, nbytes = swf_tags(work / "output.swf")
        link = work / "link-report.xml"
        if link.exists():
            lsha = hashlib.sha256(canon_link(link.read_text(errors="replace"),
                                             str(work), FLEX_HOME, ws).encode()).hexdigest()
        else:
            lsha = None
        fp.update({"swf_tags": tags, "swf_abc_sha256": swf_abc_sha256(work / "output.swf"),
                   "swf_bytes": nbytes,
                   "link_report_sha256": lsha})
    return fp


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidates", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--exec-dir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=4)
    args = ap.parse_args()
    cand_root = pathlib.Path(args.candidates)
    work_root = pathlib.Path(args.work)
    exec_root = pathlib.Path(args.exec_dir)
    work_root.mkdir(parents=True, exist_ok=True)
    exec_root.mkdir(parents=True, exist_ok=True)
    ws = str(REPO)
    manifest = json.loads((cand_root / "manifest.json").read_text())
    by_id = {c["id"]: c for c in manifest}
    fps: list[dict] = []
    with futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futs = {pool.submit(one, c["id"], c, cand_root / c["id"], work_root,
                            exec_root, ws): c["id"] for c in manifest}
        for fut in futures.as_completed(futs):
            cid = futs[fut]
            try:
                fps.append(fut.result())
            except Exception as ex:  # keep going; record failure
                fps.append({"id": cid, "tool": by_id[cid]["tool"],
                            "command": [], "exit": 125, "stdout_norm": "",
                            "stderr_norm": f"harness error: {ex}\n",
                            "swf_tags": [], "swf_abc_sha256": [], "swf_bytes": None,
                            "link_report_sha256": None,
                            "swc_entries": [], "catalog_sha256": None,
                            "swc_bytes": None,
                            "stdout_norm_sha256": "", "stderr_norm_sha256": ""})
            print(f"compiled {len(fps)}/{len(manifest)}", flush=True)
    order = [c["id"] for c in manifest]
    fps.sort(key=lambda f: order.index(f["id"]))
    pathlib.Path(args.out).write_text(json.dumps(fps, indent=1) + "\n")
    ok = sum(1 for f in fps if (by_id[f["id"]].get("valid") and f["exit"] == 0)
             or (not by_id[f["id"]].get("valid") and f["exit"] != 0))
    print(f"fingerprinted {len(fps)} cases, {ok} behave as intended")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
