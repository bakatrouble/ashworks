"""Materialize kept css-media cases and (re-)bless fingerprints (stdlib only).

Regenerates candidates deterministically (seeded) into a temp dir, runs the
kept subset through the reference binary SDK, and writes cases/<id>/ plus
cases.tsv. kept.json (checked in) records the greedy selection and deltas.
"""
# /// script
# requires-python = ">=3.11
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
from common import canon_lines, canon_link, swf_abc_sha256, swf_tags  # noqa: E402
import generate  # noqa: E402

FLEX_HOME = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))


def run_case(src: pathlib.Path, argv: list, main: str, work: pathlib.Path,
             case_id: str | None = None) -> dict:
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(src, work, ignore=shutil.ignore_patterns("fingerprint.json"))
    ws = str(pathlib.Path(__file__).resolve().parents[4])
    flex = FLEX_HOME
    cmd = [f"{flex}/bin/mxmlc", f"-link-report={work}/link-report.xml",
           f"-output={work}/output.swf", *argv, main]
    env = dict(os.environ, FLEX_HOME=flex,
               PLAYERGLOBAL_HOME=flex + "/frameworks/libs/player")
    env.pop("DISPLAY", None)
    pr = subprocess.run(cmd, cwd=work, stdin=subprocess.DEVNULL,
                        capture_output=True, text=True, timeout=300, env=env)
    so = canon_lines(pr.stdout, str(work), flex, ws)
    se = canon_lines(pr.stderr, str(work), flex, ws)
    tags, nbytes = swf_tags(work / "output.swf", case_id)
    hashes = swf_abc_sha256(work / "output.swf")
    link = work / "link-report.xml"
    link_text = canon_link(link.read_text(errors="replace"),
                           str(work), flex, ws) if link.exists() else "NONE"
    lsha = (hashlib.sha256(link_text.encode()).hexdigest()
            if link.exists() else None)
    # Hash-bearing generated classes (font/CSS embeds, FXG text) have
    # run-varying digit counts, so any SWF size derived from their names
    # (ExportAssets, DoABC) jitters run to run: compare tag names only.
    hashy = "<HASH>" in link_text
    return {"command": ["mxmlc", *argv, main], "exit": pr.returncode,
            "stdout_norm": so, "stderr_norm": se,
            "stdout_norm_sha256": hashlib.sha256(so.encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(se.encode()).hexdigest(),
            "swf_tags": tags, "swf_abc_sha256": hashes, "swf_bytes": nbytes,
            "swf_volatile": False, "link_report_sha256": lsha,
            "link_hashy": hashy}


def tags_equal(a: list, b: list, names_only: bool = False) -> bool:
    if names_only:
        return [t[0] for t in a] == [t[0] for t in b]
    return a == b


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--ids", default="")
    args = ap.parse_args()
    root = pathlib.Path(__file__).resolve().parent.parent
    kept_doc = json.loads((root / "kept.json").read_text())
    kept = {k["id"]: k for k in kept_doc["kept"]}
    only = set(args.ids.split(",")) if args.ids else None
    rows: list[tuple] = []
    bad = 0
    with tempfile.TemporaryDirectory(prefix="regen-cm-") as regen:
        cand_root = pathlib.Path(regen) / "candidates"
        manifest = {c["id"]: c for c in generate.emit(cand_root)}
        with tempfile.TemporaryDirectory(prefix="rebless-cm-") as tmp:
            for cid, k in kept.items():
                if only and cid not in only:
                    continue
                m = manifest[cid]
                # Up to 5 runs: the reference has a rare third class of
                # nondeterminism (an odd run among agreeing ones, same as
                # the blessed corpus documents). Three agreeing runs win
                # outright; otherwise take two more and keep the majority.
                runs = [run_case(cand_root / cid, m["argv"], m["main"],
                                 pathlib.Path(tmp) / f"{cid}-r{i}", cid) for i in range(3)]

                def key(r: dict) -> tuple:
                    return (r["exit"], r["stdout_norm"], r["stderr_norm"],
                            r["link_report_sha256"])

                groups: dict[tuple, list] = {}
                for r in runs:
                    groups.setdefault(key(r), []).append(r)
                best = max(groups.values(), key=len)
                if len(best) < 3:
                    runs += [run_case(cand_root / cid, m["argv"], m["main"],
                                      pathlib.Path(tmp) / f"{cid}-r{i}", cid) for i in range(3, 5)]
                    groups = {}
                    for r in runs:
                        groups.setdefault(key(r), []).append(r)
                    best = max(groups.values(), key=len)
                got = best[0]
                agree = len(best) == len(runs)
                volatile = (not all(tags_equal(r["swf_tags"], got["swf_tags"])
                                    for r in runs)) or got["link_hashy"]
                if not agree:
                    print(f"UNSTABLE-TEXT {cid} (keeping majority of {len(runs)})")
                new = {"id": cid, **{kk: vv for kk, vv in got.items()
                                     if kk not in ("swf_volatile", "link_hashy")},
                       "swf_volatile": volatile,
                       "bless_runs": len(runs),
                       "coverage_new_lines": k["new_lines"],
                       "coverage_new_branches": k["new_branches"],
                       "forced_diagnostic": False}
                if args.check:
                    fp_path = root / "cases" / cid / "fingerprint.json"
                    old = json.loads(fp_path.read_text())
                    names_only = bool(old.get("swf_tags_volatile")) or bool(new.get("swf_volatile"))
                    check_new = dict(new, swf_bytes=None, bless_runs=None,
                                     swf_volatile=None)
                    check_old = dict(old, swf_bytes=None, bless_runs=None,
                                     swf_volatile=None)
                    if names_only:
                        check_new["swf_tags"] = [[t[0], 0] for t in check_new["swf_tags"]]
                        check_old["swf_tags"] = [[t[0], 0] for t in check_old["swf_tags"]]
                        check_new["swf_abc_sha256"] = None
                        check_old["swf_abc_sha256"] = None
                    if check_new != check_old:
                        print(f"MISMATCH {cid}")
                        bad += 1
                    else:
                        print(f"ok {cid}")
                else:
                    dest = root / "cases" / cid
                    if dest.exists():
                        shutil.rmtree(dest)
                    shutil.copytree(cand_root / cid, dest)
                    (dest / "fingerprint.json").write_text(json.dumps(new, indent=1) + "\n")
                    print(f"blessed {cid} exit={got['exit']}"
                          + (" volatile-tags" if volatile else ""))
                rows.append((cid, " ".join(new["command"]),
                             f"cases/{cid}/fingerprint.json", k["new_lines"]))
    if not args.check:
        merged: dict[str, tuple] = {}
        tsv_path = root / "cases.tsv"
        if args.ids and tsv_path.exists():
            for line in tsv_path.read_text().splitlines()[1:]:
                if line.strip():
                    parts = line.split("\t")
                    merged[parts[0]] = (parts[0], parts[1], parts[2], int(parts[3]))
        for r in rows:
            merged[r[0]] = r
        tsv = "id\tcommand\tfingerprint\tcover_lines\n" + "".join(
            "%s\t%s\t%s\t%d\n" % merged[k] for k in sorted(merged))
        tsv_path.write_text(tsv)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
