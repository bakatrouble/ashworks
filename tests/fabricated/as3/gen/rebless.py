"""Re-bless fabricated AS3 fingerprints from the reference compiler (stdlib)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import argparse
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from compile_all import canon, canon_lines, swf_abc_sha256, swf_tags  # noqa: E402
from common import main_class_name  # noqa: E402

FLEX_HOME = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))


def load_index(root: pathlib.Path) -> list[dict]:
    rows = []
    for line in (root / "cases.tsv").read_text().splitlines()[1:]:
        if not line.strip():
            continue
        cid, cmd, _fp, _dl = line.split("\t")[:4]
        rows.append({"id": cid, "argv": cmd.split()[1:]})
    return rows


def run_case(root: pathlib.Path, cid: str, argv: list[str], work: pathlib.Path) -> dict:
    src = root / "cases" / cid
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(src, work, ignore=shutil.ignore_patterns("fingerprint.json"))
    ws = str(root.parents[2])
    flex = FLEX_HOME
    main = f"{main_class_name(cid)}.as"
    args = list(argv)
    assert args[-1] == main, f"{cid}: last arg must be {main}"
    cmd = [f"{flex}/bin/mxmlc", f"-link-report={work}/link-report.xml",
           f"-output={work}/output.swf", *args]
    env = dict(os.environ, FLEX_HOME=flex,
               PLAYERGLOBAL_HOME=flex + "/frameworks/libs/player")
    pr = subprocess.run(cmd, cwd=work, stdin=subprocess.DEVNULL,
                        capture_output=True, text=True, timeout=300, env=env)
    so = canon_lines(pr.stdout, str(work), flex, ws)
    se = canon_lines(pr.stderr, str(work), flex, ws)
    tags, nbytes = swf_tags(work / "output.swf")
    hashes = swf_abc_sha256(work / "output.swf")
    link = work / "link-report.xml"
    volatile = "-debug=true" in argv
    # Declared `link_sizes_masked` in the stored fingerprint also masks.
    declared = json.loads((src / "fingerprint.json").read_text()).get(
        "link_sizes_masked", False)
    lsha = (hashlib.sha256(canon(link.read_text(errors="replace"), str(work), flex, ws,
                                 mask_sizes=volatile or bool(declared)).encode()).hexdigest()
            if link.exists() else None)
    return {"id": cid, "command": ["mxmlc", *args], "exit": pr.returncode,
            "stdout_norm": so, "stderr_norm": se,
            "stdout_norm_sha256": hashlib.sha256(so.encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(se.encode()).hexdigest(),
            "swf_tags": tags, "swf_abc_sha256": hashes, "swf_bytes": nbytes,
            "link_report_sha256": lsha}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--ids", default="")
    args = ap.parse_args()
    root = pathlib.Path(__file__).resolve().parent.parent
    rows = load_index(root)
    only = set(args.ids.split(",")) if args.ids else None
    bad = 0
    with tempfile.TemporaryDirectory(prefix="rebless-as3-") as tmp:
        for row in rows:
            if only and row["id"] not in only:
                continue
            got = run_case(root, row["id"], row["argv"], pathlib.Path(tmp) / row["id"])
            fp_path = root / "cases" / row["id"] / "fingerprint.json"
            old = json.loads(fp_path.read_text())
            merged = dict(old)
            merged.update({k: got[k] for k in (
                "command", "exit", "stdout_norm", "stderr_norm",
                "stdout_norm_sha256", "stderr_norm_sha256",
                "swf_tags", "swf_abc_sha256", "swf_bytes", "link_report_sha256")})
            if args.check:
                check_old, check_new = dict(old), dict(merged)
                # Reference SWF bytes carry a volatile field (observed: 2 bytes
                # in a DoABC payload, varying run to run even for non-debug
                # builds; debug builds vary more). Tag names/sizes are stable
                # and are the golden; raw byte counts are informational only.
                check_old = dict(check_old, swf_bytes=None)
                check_new = dict(check_new, swf_bytes=None)
                if old.get("swf_volatile"):
                    # -debug builds embed more volatile bytes in DoABC payloads:
                    # compare tag names only, ignore sizes/bytes.
                    check_old = dict(check_old, swf_abc_sha256=None,
                                     swf_tags=[[t[0], 0] for t in check_old["swf_tags"]])
                    check_new = dict(check_new, swf_abc_sha256=None,
                                     swf_tags=[[t[0], 0] for t in check_new["swf_tags"]])
                if check_new != check_old:
                    print(f"MISMATCH {row['id']}")
                    bad += 1
                else:
                    print(f"ok {row['id']}")
            else:
                fp_path.write_text(json.dumps(merged, indent=1) + "\n")
                print(f"blessed {row['id']} exit={got['exit']}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
