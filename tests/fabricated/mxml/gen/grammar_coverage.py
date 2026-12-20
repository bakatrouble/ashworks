#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""JaCoCo delta for the Grammar.jj error-parity cases (FLEX-30).

Methodology mirrors `tests/coverage/measure.sh` (blessed corpus staging)
and `tests/fabricated/mxml/gen/greedy.py` (per-case agent runs + XML
line/branch unions): every case compiles under the JaCoCo agent via
`tests/coverage/mxmlc-jacoco.sh` against the binary SDK, execs merge
into a before-union (blessed corpus + as3/mutation/mxml fabricated
cases as they stood before e72-e98) and an after-union (before + the
new Grammar.jj error cases), and per-package LINE/BRANCH counters for
`flex2.compiler.mxml*` / `macromedia.asc.parser` are diffed. Xerces
patch scanner packages are reported as a supplementary line.

Usage: python3 grammar_coverage.py [--work DIR] [--jobs N]
Writes <work>/summary.json (package deltas, per-case new lines/branches
for the new cases, uncovered lines in the touched Java files).
Standard library only.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
FLEX_HOME = os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin")
SDK_SRC = ROOT / "apache-flex-sdk-4.16.1-src"
JACOCO_HOME = Path.home() / "tmp/coverage/jacoco-0.8.16"
JAVA_COV = "/usr/lib/jvm/java-8-openjdk/jre/bin/java"
WRAP = ROOT / "tests/coverage/mxmlc-jacoco.sh"
NEW_PREFIXES = tuple(f"e{n}" for n in range(72, 114))
IN_SCOPE = ("flex2/compiler/mxml", "macromedia/asc/parser")
TOUCHED_FILES = {
    "flex2/compiler/mxml": [
        "InterfaceCompiler.java",
        "Parser.java",
        "dom/MxmlScanner.java",
        "dom/ScannerError.java",
        "analyzer/SyntaxAnalyzer.java",
        "builder/DocumentBuilder.java",
        "builder/ModelBuilder.java",
    ],
}


def is_new_case(case_id: str) -> bool:
    match = re.match(r"e(\d+)-", case_id)
    return bool(match) and 72 <= int(match.group(1)) <= 114


def run_job(job: dict, work: Path) -> str:
    tag = job["tag"]
    dest = work / "execs" / f"{tag}.exec"
    if dest.exists() and dest.stat().st_size > 0:
        return tag
    stage = work / "stage" / tag
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    if job["kind"] == "blessed":
        shutil.copy(job["src"], stage / Path(job["src"]).name)
        args = ["-link-report=link-report.xml", "-output=output.swf", Path(job["src"]).name]
    else:
        for item in Path(job["dir"]).iterdir():
            if item.is_file() and item.name not in {"expect.json", "fingerprint.json"}:
                shutil.copy(item, stage / item.name)
        args = job["command"][1:]
    env = dict(os.environ)
    env.update(
        {
            "FLEX_HOME": FLEX_HOME,
            "PLAYERGLOBAL_HOME": FLEX_HOME + "/frameworks/libs/player",
            "JACOCO_AGENT": str(JACOCO_HOME / "lib/jacocoagent.jar"),
            "JAVA_COV": JAVA_COV,
        }
    )
    env.pop("DISPLAY", None)
    try:
        subprocess.run(
            ["bash", str(WRAP), str(dest), *args],
            cwd=stage,
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=240,
            check=False,
        )
    except subprocess.TimeoutExpired:
        print(f"TIMEOUT {tag}")
    return tag


def discover_jobs() -> tuple[list[dict], list[dict]]:
    before: list[dict] = []
    new: list[dict] = []
    corpus = ROOT / "tests/corpus.tsv"
    for line in corpus.read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) < 3:
            continue
        name, _tier, _kind, src = cols[0], cols[1], cols[2], cols[3] if len(cols) > 3 else ""
        src_path = SDK_SRC / src
        if src and src_path.is_file():
            before.append({"tag": f"blessed-{name}", "kind": "blessed", "src": str(src_path)})
    for area, fname in [("mxml", "expect.json"), ("as3", "fingerprint.json"), ("mutation", "fingerprint.json")]:
        cases_dir = ROOT / "tests/fabricated" / area / "cases"
        for case_dir in sorted(p for p in cases_dir.iterdir() if p.is_dir()):
            fp = case_dir / fname
            if not fp.is_file():
                continue
            data = json.loads(fp.read_text())
            command = data.get("command") or []
            if not command:
                continue
            job = {"tag": f"{area}-{case_dir.name}", "kind": "case", "dir": str(case_dir), "command": command}
            if area == "mxml" and is_new_case(case_dir.name):
                new.append(job)
            else:
                before.append(job)
    return before, new


def merge_and_report(execs: list[Path], name: str, work: Path) -> Path:
    cli = str(JACOCO_HOME / "lib/jacococli.jar")
    merged = work / f"{name}.exec"
    if not merged.exists():
        subprocess.run(
            [JAVA_COV, "-jar", cli, "merge", *[str(e) for e in execs], "--destfile", str(merged)],
            check=True,
            capture_output=True,
            timeout=600,
        )
    xml = work / f"{name}.xml"
    if not xml.exists():
        cmd = [
            JAVA_COV, "-jar", cli, "report", str(merged),
            "--classfiles", f"{FLEX_HOME}/lib/mxmlc.jar",
            "--classfiles", f"{FLEX_HOME}/lib/asc.jar",
            "--classfiles", f"{FLEX_HOME}/lib/external/xercesPatch.jar",
            "--sourcefiles", str(SDK_SRC / "modules/compiler/src/java"),
            "--sourcefiles", str(SDK_SRC / "modules/asc/src/java"),
            "--sourcefiles", str(SDK_SRC / "modules/thirdparty/xerces-patch/src/java"),
            "--xml", str(xml),
        ]
        subprocess.run(cmd, check=True, capture_output=True, timeout=600)
    return xml


def package_counters(xml_path: Path) -> dict[str, dict[str, tuple[int, int]]]:
    tree = ET.parse(xml_path)
    out: dict[str, dict[str, tuple[int, int]]] = {}
    for pkg in tree.getroot().iter("package"):
        name = pkg.get("name", "").replace("/", ".")
        for counter in pkg.iter("counter"):
            if counter.get("type") in {"LINE", "BRANCH"}:
                out.setdefault(name, {})[counter.get("type")] = (
                    int(counter.get("covered", "0")),
                    int(counter.get("missed", "0")),
                )
    return out


def covered_items(xml_path: Path, missed_items: bool = False) -> set[tuple[str, str, int, str]]:
    tree = ET.parse(xml_path)
    items: set[tuple[str, str, int, str]] = set()
    for pkg in tree.getroot().iter("package"):
        name = pkg.get("name", "").replace("/", ".")
        if not any(name.replace(".", "/").startswith(p) for p in IN_SCOPE):
            continue
        for sf in pkg.iter("sourcefile"):
            fname = sf.get("name", "")
            for line in sf.iter("line"):
                nr = int(line.get("nr", "0"))
                if int(line.get("ci", "0")) > 0:
                    items.add((name, fname, nr, "line"))
                if int(line.get("cb", "0")) > 0:
                    items.add((name, fname, nr, "branch"))
    return items


def uncovered_lines(xml_path: Path) -> dict[str, list[int]]:
    tree = ET.parse(xml_path)
    out: dict[str, list[int]] = {}
    for pkg in tree.getroot().iter("package"):
        name = pkg.get("name", "").replace("/", ".")
        for sf in pkg.iter("sourcefile"):
            fname = sf.get("name", "")
            key = f"{name}/{fname}"
            for line in sf.iter("line"):
                if int(line.get("mi", "0")) > 0:
                    out.setdefault(key, []).append(int(line.get("nr", "0")))
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--work", default=os.path.expanduser("~/tmp/cov-gramerrors"))
    ap.add_argument("--jobs", type=int, default=8)
    args = ap.parse_args()
    work = Path(args.work)
    (work / "execs").mkdir(parents=True, exist_ok=True)
    (work / "stage").mkdir(parents=True, exist_ok=True)
    before_jobs, new_jobs = discover_jobs()
    print(f"before jobs={len(before_jobs)} new jobs={len(new_jobs)}", flush=True)
    all_jobs = before_jobs + new_jobs
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for i, _tag in enumerate(pool.map(lambda j: run_job(j, work), all_jobs)):
            if (i + 1) % 50 == 0:
                print(f"  ran {i + 1}/{len(all_jobs)}", flush=True)
    before_execs = [work / "execs" / f"{j['tag']}.exec" for j in before_jobs]
    before_execs = [e for e in before_execs if e.exists()]
    new_execs = [work / "execs" / f"{j['tag']}.exec" for j in new_jobs]
    new_execs = [e for e in new_execs if e.exists()]
    print(f"execs before={len(before_execs)} new={len(new_execs)}", flush=True)
    before_xml = merge_and_report(before_execs, "before", work)
    after_xml = merge_and_report(before_execs + new_execs, "after", work)
    before_pkgs = package_counters(before_xml)
    after_pkgs = package_counters(after_xml)
    summary: dict = {"packages": {}, "new_cases": {}}
    for name in sorted(set(before_pkgs) | set(after_pkgs)):
        if not (name.startswith("flex2.compiler.mxml") or name == "macromedia.asc.parser" or name.startswith("org.apache.xerces")):
            continue
        summary["packages"][name] = {}
        for kind in ["LINE", "BRANCH"]:
            b_cov, b_miss = before_pkgs.get(name, {}).get(kind, (0, 0))
            a_cov, a_miss = after_pkgs.get(name, {}).get(kind, (0, 0))
            summary["packages"][name][kind] = {
                "before_covered": b_cov,
                "before_missed": b_miss,
                "after_covered": a_cov,
                "after_missed": a_miss,
                "delta_covered": a_cov - b_cov,
            }
    before_items = covered_items(before_xml)
    cli = str(JACOCO_HOME / "lib/jacococli.jar")
    for job in new_jobs:
        case_id = job["tag"].removeprefix("mxml-")
        exec_path = work / "execs" / f"{job['tag']}.exec"
        xml_path = work / f"case-{job['tag']}.xml"
        if not xml_path.exists() and exec_path.exists():
            subprocess.run(
                [JAVA_COV, "-jar", cli, "report", str(exec_path),
                 "--classfiles", f"{FLEX_HOME}/lib/mxmlc.jar",
                 "--classfiles", f"{FLEX_HOME}/lib/asc.jar",
                 "--sourcefiles", str(SDK_SRC / "modules/compiler/src/java"),
                 "--sourcefiles", str(SDK_SRC / "modules/asc/src/java"),
                 "--xml", str(xml_path)],
                capture_output=True,
                timeout=300,
                check=False,
            )
        items = covered_items(xml_path) if xml_path.exists() else set()
        fresh = items - before_items
        summary["new_cases"][case_id] = {
            "new_lines": sum(1 for it in fresh if it[3] == "line"),
            "new_branches": sum(1 for it in fresh if it[3] == "branch"),
        }
    summary["uncovered_before"] = {
        k: v for k, v in uncovered_lines(before_xml).items()
        if any(k.startswith(p + "/") and Path(k).name in files for p, files in TOUCHED_FILES.items())
    }
    (work / "summary.json").write_text(json.dumps(summary, indent=1, sort_keys=True))
    for name, kinds in summary["packages"].items():
        for kind, vals in kinds.items():
            if vals["delta_covered"] or vals["before_covered"]:
                print(f"{name} {kind}: {vals['before_covered']} -> {vals['after_covered']} (delta {vals['delta_covered']:+d})")
    print(json.dumps(summary["new_cases"], indent=1, sort_keys=True))
    print(f"summary: {work / 'summary.json'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
