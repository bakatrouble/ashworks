"""Compile theme/skin candidates under JaCoCo and record fingerprints (stdlib only)."""
# /// script
# requires-python = ">=3.11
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

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from common import canon_lines, canon_link, swf_abc_sha256, swf_tags  # noqa: E402

FLEX_HOME = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
REPO = pathlib.Path(__file__).resolve().parents[4]
WRAP = REPO / "tests" / "coverage" / "mxmlc-jacoco.sh"
JAVA_COV = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
JACOCO_AGENT = os.environ.get(
    "JACOCO_AGENT", os.path.expanduser("~/tmp/coverage/jacoco-0.8.16/lib/jacocoagent.jar"))


def one(cid: str, cand_dir: pathlib.Path, work_root: pathlib.Path,
        exec_root: pathlib.Path, ws: str, argv: list, main: str) -> dict:
    work = work_root / cid
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(cand_dir, work)
    exe = exec_root / f"{cid}.exec"
    if exe.exists():
        exe.unlink()
    tail = [*argv, main] if main else list(argv)
    # Bare candidates (resource-module compiles) supply their own I/O
    # flags, like the cli-config area's bare cases: no injection.
    inject = ([f"-link-report={work}/link-report.xml",
               f"-output={work}/output.swf"] if main else [])
    cmd = ["bash", str(WRAP), str(exe), *inject, *tail]
    env = dict(os.environ, FLEX_HOME=FLEX_HOME,
               PLAYERGLOBAL_HOME=FLEX_HOME + "/frameworks/libs/player",
               JAVA_COV=JAVA_COV, JACOCO_AGENT=JACOCO_AGENT)
    env.pop("DISPLAY", None)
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
    tags, nbytes = swf_tags(work / "output.swf", cid)
    hashes = swf_abc_sha256(work / "output.swf")
    link = work / "link-report.xml"
    if link.exists():
        lsha = hashlib.sha256(canon_link(link.read_text(errors="replace"),
                                          str(work), FLEX_HOME, ws).encode()).hexdigest()
    else:
        lsha = None
    return {"id": cid, "command": ["mxmlc", *tail], "exit": rc,
            "stdout_norm": so_n, "stderr_norm": se_n,
            "swf_tags": tags, "swf_abc_sha256": hashes, "swf_bytes": nbytes,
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
    manifest = json.loads((cand_root / "manifest.json").read_text())
    fps: list[dict] = []
    with futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futs = {pool.submit(one, c["id"], cand_root / c["id"], work_root,
                            exec_root, ws, c["argv"], c["main"]): c["id"] for c in manifest}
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
    order = [c["id"] for c in manifest]
    fps.sort(key=lambda f: order.index(f["id"]))
    pathlib.Path(args.out).write_text(json.dumps(fps, indent=1) + "\n")
    ok = sum(1 for f in fps if (f["id"].split("-")[1] == "v" and f["exit"] == 0)
             or (f["id"].split("-")[1] == "i" and f["exit"] != 0))
    print(f"fingerprinted {len(fps)} cases, {ok} behave as intended")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
