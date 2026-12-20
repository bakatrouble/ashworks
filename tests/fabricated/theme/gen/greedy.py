"""Greedy coverage selection for fabricated theme/skin cases (stdlib only)."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import os
import pathlib
import subprocess
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from common import AREA_PREFIXES, in_area  # noqa: E402

FLEX_HOME = os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
JACOCO_HOME = os.environ.get("JACOCO_HOME", os.path.expanduser("~/tmp/coverage/jacoco-0.8.16"))
JAVA_COV = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
CLI = os.path.join(JACOCO_HOME, "lib", "jacococli.jar")


def report_one(exec_path: pathlib.Path, out_xml: pathlib.Path) -> None:
    cmd = [JAVA_COV, "-jar", CLI, "report", str(exec_path)]
    for jar in ("mxmlc", "asc", "fxgutils", "swfutils"):
        cmd += ["--classfiles", f"{FLEX_HOME}/lib/{jar}.jar"]
    cmd += ["--xml", str(out_xml)]
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    subprocess.run(cmd, check=True, capture_output=True, timeout=300, env=env)


def covered_sets(xml_path: str) -> tuple[set, set]:
    lines: set = set()
    branches: set = set()
    root = ET.parse(xml_path).getroot()
    for pkg in root.iter("package"):
        name = pkg.get("name", "").replace("/", ".")
        for sf in pkg.iter("sourcefile"):
            sname = sf.get("name") or ""
            if not in_area(name, sname):
                continue
            for ln in sf.iter("line"):
                key = (name + "/" + sname, ln.get("nr"))
                if int(ln.get("ci", 0)) > 0:
                    lines.add(key)
                if int(ln.get("mi", 0)) > 0:
                    pass
                if int(ln.get("cb", 0)) > 0:
                    branches.add(key)
    return lines, branches


def cmd_percase(args: argparse.Namespace) -> int:
    covdir = pathlib.Path(args.covdir)
    covdir.mkdir(parents=True, exist_ok=True)
    ids = [ln.strip() for ln in pathlib.Path(args.ids).read_text().split() if ln.strip()]
    if args.shard:
        idx, total = (int(x) for x in args.shard.split("/"))
        ids = [c for i, c in enumerate(ids) if i % total == idx]
    done = 0
    for cid in ids:
        dest = covdir / f"{cid}.json"
        if dest.exists() and not args.force:
            done += 1
            continue
        exe = pathlib.Path(args.exec_dir) / f"{cid}.exec"
        xml = covdir / f"{cid}.xml"
        if not exe.exists():
            dest.write_text(json.dumps({"id": cid, "lines": [], "branches": []}))
            continue
        report_one(exe, xml)
        lines, branches = covered_sets(str(xml))
        dest.write_text(json.dumps({"id": cid,
                                    "lines": sorted(f"{a}:{b}" for a, b in lines),
                                    "branches": sorted(f"{a}:{b}" for a, b in branches)}))
        xml.unlink(missing_ok=True)
        done += 1
        print(f"percase {done} {cid} lines={len(lines)} branches={len(branches)}", flush=True)
    return 0


def load_set(path: str) -> tuple[set, set]:
    lines, branches = covered_sets(path)
    return ({f"{a}:{b}" for a, b in lines}, {f"{a}:{b}" for a, b in branches})


def cmd_greedy(args: argparse.Namespace) -> int:
    covdir = pathlib.Path(args.covdir)
    manifest = [ln.strip() for ln in pathlib.Path(args.ids).read_text().split() if ln.strip()]
    base_lines, base_branches = load_set(args.baseline_xml)
    print(f"baseline area lines={len(base_lines)} branches={len(base_branches)}", flush=True)
    seen_lines, seen_branches = set(base_lines), set(base_branches)
    kept: list[dict] = []
    for cid in manifest:
        doc = json.loads((covdir / f"{cid}.json").read_text())
        new_l = sum(1 for k in doc["lines"] if k not in seen_lines)
        new_b = sum(1 for k in doc["branches"] if k not in seen_branches)
        if new_l > 0 or new_b > 0:
            kept.append({"id": cid, "new_lines": new_l, "new_branches": new_b})
            seen_lines.update(doc["lines"])
            seen_branches.update(doc["branches"])
    print(f"kept {len(kept)} cases", flush=True)
    for k in kept:
        print(f"keep {k['id']} +{k['new_lines']}l +{k['new_branches']}b", flush=True)
    add_l = len(seen_lines) - len(base_lines)
    add_b = len(seen_branches) - len(base_branches)
    print(f"total new area lines={add_l} branches={add_b}", flush=True)
    pathlib.Path(args.out).write_text(json.dumps(
        {"kept": kept, "new_lines": add_l, "new_branches": add_b,
         "prefixes": list(AREA_PREFIXES)}, indent=1) + "\n")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("percase")
    p.add_argument("--ids", required=True)
    p.add_argument("--exec-dir", required=True)
    p.add_argument("--covdir", required=True)
    p.add_argument("--shard", default="")
    p.add_argument("--force", action="store_true")
    p.set_defaults(fn=cmd_percase)
    g = sub.add_parser("greedy")
    g.add_argument("--ids", required=True)
    g.add_argument("--covdir", required=True)
    g.add_argument("--baseline-xml", required=True)
    g.add_argument("--out", required=True)
    g.set_defaults(fn=cmd_greedy)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
