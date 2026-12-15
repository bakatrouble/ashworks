"""Coverage-only SWF action/movie model and flash.util runner: Java reference JaCoCo exec + port gaps.

Stages each case in tests/coverage/cases/swfmodel/, compiles the Java probe with
``javac --release 8`` against the shipped jars, runs it under the JaCoCo agent,
merges the case execs with the reachability baseline exec, and reports class- and
source-file-level line deltas for the SWF model / utility families.  It also
recomputes the toolkit reachability gaps before and after so the per-file missed
*reachable* delta is reproducible.

Every case is a Java-only API probe: there is no Rust counterpart, so a port gap
row is recorded with ``port_available: false``.  No Rust behavior, fingerprints,
masks, divergence tables, corpus indexes or blessed corpus files are read or
written; cases are coverage inputs only.

# /// script
# requires-python = ">=3.11"
# ///
"""
from __future__ import annotations

import argparse
import csv
import json
import pathlib
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit import common  # noqa: E402

DEFAULT_CASES = common.ROOT / "tests/coverage/cases/swfmodel"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_BASELINE_XML = pathlib.Path.home() / "tmp/reach/merged.xml"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREVIOUS = pathlib.Path.home() / "tmp/covtool/reach/summary.json"
TOOLKIT = common.ROOT / "tests/coverage/coverage_toolkit.py"

# Fully qualified so that e.g. flash.util.StringUtils cannot pick up
# flex.messaging.util.StringUtils.
TARGET_RE = re.compile(
    r"(flash\.swf\.Action|flash\.swf\.types\.ActionList|"
    r"flash\.swf\.MovieDecoder|flash\.swf\.SwfDecoder|"
    r"flash\.swf\.TagHandler|flash\.swf\.DebugEncoder|"
    r"flash\.swf\.tags\.DefineMorphShape|flash\.swf\.tags\.DefineButtonSound|"
    r"flash\.swf\.tags\.DefineButton|flash\.swf\.types\.StyleChangeRecord|"
    r"flash\.swf\.types\.ButtonRecord|flash\.util\.FileUtils|"
    r"flash\.util\.Base64|flash\.util\.StringUtils|"
    r"flash\.util\.ExceptionUtil|flash\.util\.LRUCache)(?:\.|\$|$)"
)
# (package dotted, sourcefile) pairs for the named target files.
TARGET_FILES = {
    ("flash.swf", "Action.java"),
    ("flash.swf.types", "ActionList.java"),
    ("flash.swf", "MovieDecoder.java"),
    ("flash.swf", "SwfDecoder.java"),
    ("flash.swf", "TagHandler.java"),
    ("flash.swf", "DebugEncoder.java"),
    ("flash.swf.tags", "DefineMorphShape.java"),
    ("flash.swf.tags", "DefineButtonSound.java"),
    ("flash.swf.tags", "DefineButton.java"),
    ("flash.swf.types", "StyleChangeRecord.java"),
    ("flash.swf.types", "ButtonRecord.java"),
    ("flash.util", "FileUtils.java"),
    ("flash.util", "Base64.java"),
    ("flash.util", "StringUtils.java"),
    ("flash.util", "ExceptionUtil.java"),
    ("flash.util", "LRUCache.java"),
}


def load_classes(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out: dict[str, tuple[int, int]] = {}
    if not path.is_file():
        return out
    with path.open() as fh:
        for row in csv.DictReader(fh):
            if "CLASS" not in row:
                continue
            out[f"{row['PACKAGE']}.{row['CLASS']}"] = (
                int(row["LINE_MISSED"]), int(row["LINE_COVERED"]))
    return out


def class_sourcefiles(xml_path: pathlib.Path) -> dict[str, str]:
    """Map dotted class name -> source file name from a JaCoCo report."""
    out: dict[str, str] = {}
    if not xml_path.is_file():
        return out
    root = ET.parse(xml_path).getroot()
    for cls in root.iter("class"):
        sf = cls.get("sourcefilename")
        if sf:
            out[cls.get("name", "").replace("/", ".").replace("$", ".")] = sf
    return out


def by_sourcefile(classes: dict[str, tuple[int, int]],
                  cmap: dict[str, str]) -> dict[str, tuple[int, int]]:
    """Sum only target classes by source file name (avoids same-name collisions)."""
    out: dict[str, list[int]] = {}
    for key, (m, c) in classes.items():
        if not TARGET_RE.search(key):
            continue
        sf = cmap.get(key)
        if not sf:
            continue
        pair = out.setdefault(sf, [0, 0])
        pair[0] += m
        pair[1] += c
    return {k: (v[0], v[1]) for k, v in out.items()}


def load_reachable_files(path: pathlib.Path) -> dict[tuple[str, str], dict[str, int]]:
    """Read toolkit missed-files.tsv into (package, sourcefile) -> stats."""
    out: dict[tuple[str, str], dict[str, int]] = {}
    if not path.is_file():
        return out
    with path.open() as fh:
        for row in csv.DictReader(fh, delimiter="\t"):
            key = (row.get("package", ""), row.get("sourcefile", ""))
            if key not in TARGET_FILES:
                continue
            out[key] = {
                "missed_lines": int(row.get("missed_lines", 0)),
                "covered_lines": int(row.get("covered_lines", 0)),
                "reachable_lines": int(row.get("reachable_lines", 0)),
            }
    return out


def stage(case: pathlib.Path, work: pathlib.Path) -> None:
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True, exist_ok=True)
    for entry in case.iterdir():
        if entry.name == "case.json":
            continue
        if entry.is_dir():
            shutil.copytree(entry, work / entry.name)
        else:
            shutil.copy2(entry, work / entry.name)


def run_gaps(summary_xml: pathlib.Path, out_dir: pathlib.Path,
             reach_tsv: pathlib.Path, previous: pathlib.Path) -> None:
    cmd = [sys.executable, str(TOOLKIT), "gaps", "--reach-tsv", str(reach_tsv),
           "--xml", str(summary_xml), "--out-dir", str(out_dir),
           "--previous-summary", str(previous)]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        print(f"WARN: gaps recompute failed: {proc.stderr.strip()[:300]}", file=sys.stderr)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--baseline-xml", type=pathlib.Path, default=DEFAULT_BASELINE_XML)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--previous-summary", type=pathlib.Path, default=DEFAULT_PREVIOUS)
    ap.add_argument("--javac", default="javac")
    args = ap.parse_args()

    out = args.out
    for sub in ("work", "exec"):
        shutil.rmtree(out / sub, ignore_errors=True)
        (out / sub).mkdir(parents=True, exist_ok=True)

    agent = common.JACOCO / "lib/jacocoagent.jar"
    lib_cp = str(common.FLEX_HOME / "lib" / "*")

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs, gaps, execs = [], [], []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta["tool"]
        work = out / "work" / cid
        stage(case, work)
        dest = out / "exec" / f"{cid}.exec"
        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": False,
                     "port_note": "no Rust counterpart for Java-only API probe"}

        if tool != "javac-probe":
            row["error"] = f"unknown tool {tool}"
            runs.append(row); gaps.append(gap)
            continue
        helper = meta["helper"]
        prc, _, pse = common.run_cmd(
            [args.javac, "--release", "8", "-nowarn", "-cp", lib_cp, helper], work)
        row["javac_exit"] = prc
        if prc != 0:
            row["error"] = pse.strip().splitlines()[-1] if pse.strip() else "javac failed"
            gap["error"] = row["error"]
            runs.append(row); gaps.append(gap)
            print(f"{cid:20} JAVAC FAILED", flush=True)
            continue
        tool_args = list(meta.get("tool_args", []))
        for asset in meta.get("assets", []):
            asset_path = work / "assets" / asset
            if asset_path.is_file():
                tool_args.append(str(asset_path))
        rc, so, se = common.run_cmd(
            [common.JAVA_COV, f"-javaagent:{agent}=destfile={dest},append=false",
             "-cp", f".:{lib_cp}", pathlib.Path(helper).stem, *tool_args],
            work, {"LC_ALL": "C"})
        _, so_sha = common.normalize(so, work)
        se_raw, se_sha = common.normalize(se, work)
        if dest.is_file() and dest.stat().st_size > 0:
            execs.append(dest)
        row.update({"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw[:800], "exec": dest.is_file()})
        gap.update({"reference_exit": rc, "reference_stdout_sha256": so_sha,
                    "reference_stderr_sha256": se_sha})
        runs.append(row); gaps.append(gap)
        print(f"{cid:20} tool={tool:12} exit={rc} exec={dest.is_file()}", flush=True)

    (out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(g, sort_keys=True) + "\n" for g in gaps))

    before_exec = out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    common.jacoco_report(before_exec, out / "before.xml", out / "before.csv")
    merged = out / "merged.exec"
    merged.unlink(missing_ok=True)  # jacococli merge appends
    common.jacoco_merge([before_exec, *execs], merged)
    common.jacoco_report(merged, out / "report.xml", out / "report.csv")

    before = load_classes(out / "before.csv")
    after = load_classes(out / "report.csv")
    cmap_before = class_sourcefiles(out / "before.xml")
    cmap_after = class_sourcefiles(out / "report.xml")
    cmap = {**cmap_before, **cmap_after}

    changed = []
    print(f"\ncases: {len(cases)} execs: {len(execs)}")
    print(f"{'class':52} {'line missed':>14} {'line covered':>14}")
    for key in sorted(set(before) | set(after)):
        if not TARGET_RE.search(key):
            continue
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            changed.append({"class": key, "line_missed_before": bm,
                            "line_missed_after": am, "line_covered_before": bc,
                            "line_covered_after": ac})
            print(f"{key:52} {bm:5}->{am:<8} {bc:5}->{ac:<8}")
    (out / "delta.json").write_text(json.dumps(changed, indent=2) + "\n")

    bf = by_sourcefile(before, cmap)
    af = by_sourcefile(after, cmap)
    files = []
    for sf in sorted(set(bf) | set(af)):
        bm, bc = bf.get(sf, (0, 0))
        am, ac = af.get(sf, (0, 0))
        if (bm, bc) != (am, ac):
            files.append({"sourcefile": sf, "line_missed_before": bm,
                          "line_missed_after": am, "line_covered_before": bc,
                          "line_covered_after": ac})
    (out / "file_delta.json").write_text(json.dumps(files, indent=2) + "\n")
    print("\nper-source-file missed before -> after:")
    for f in files:
        print(f"  {f['sourcefile']:28} {f['line_missed_before']:4}->"
              f"{f['line_missed_after']:<4} covered {f['line_covered_before']:4}->"
              f"{f['line_covered_after']:<4}")

    # Reachability gaps before and after, with per-target-file missed reachable.
    run_gaps(out / "before.xml", out / "gaps-before", args.reach_tsv, args.previous_summary)
    run_gaps(out / "report.xml", out / "gaps-after", args.reach_tsv, args.previous_summary)
    rb = load_reachable_files(out / "gaps-before/missed-files.tsv")
    ra = load_reachable_files(out / "gaps-after/missed-files.tsv")
    reach_delta = []
    for key in sorted(TARGET_FILES):
        b = rb.get(key, {})
        a = ra.get(key, {})
        reach_delta.append({
            "package": key[0], "sourcefile": key[1],
            "missed_reachable_before": b.get("missed_lines", 0),
            "missed_reachable_after": a.get("missed_lines", 0),
            "covered_reachable_before": b.get("covered_lines", 0),
            "covered_reachable_after": a.get("covered_lines", 0),
        })
    (out / "reachable_file_delta.json").write_text(
        json.dumps(reach_delta, indent=2) + "\n")
    for s in ("before", "after"):
        summary = out / f"gaps-{s}/summary.json"
        if summary.is_file():
            v = json.loads(summary.read_text())
            print(f"\nreachable gaps {s}: covered={v['covered_reachable_lines']} "
                  f"missed={v['missed_reachable_lines']} "
                  f"pct={v['reachable_coverage_pct']}")
    print("\nper-target-file missed reachable before -> after:")
    for r in reach_delta:
        print(f"  {r['package']}/{r['sourcefile']:24} "
              f"{r['missed_reachable_before']:4}->{r['missed_reachable_after']:<4}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
