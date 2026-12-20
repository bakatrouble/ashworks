"""Coverage-only MXML DOM-to-representation builder/analyzer/parser runner.

Stages each case in tests/coverage/cases/mxmlbuilder/, runs the reference
mxmlc under the JaCoCo agent, optionally runs a port ashworks-compat (mxmlc) with identical
arguments, merges the case execs with the baseline exec and reports the
line/branch coverage delta for the MXML builder / analyzer / parser area.

Also refreshes the reachability gap report twice (baseline XML and the new
merged XML) against the committed toolkit so the reachable in-scope delta is
reproducible. No fingerprints, masks, divergence tables or corpus harness
files are read or written; cases are coverage inputs only.

This script is disjoint from the rep/text-generation script (mxmlrep) and from
the ASC semantics/codegen, CSS/theme/config and media-transcoding scripts.
Its baseline is the raw reach exec (~/tmp/reach/merged.exec), so every delta
below is attributable to the mxmlbuilder cases alone.

# /// script
# requires-python = ">=3.11"
# ///
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
WRAPPER = ROOT / "tests/coverage/mxmlc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/mxmlbuilder"
# Baseline is the raw reach exec, so this script's delta measures only the new
# mxmlbuilder cases (the rep/text-gen script's coverage is not in this baseline).
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_BASELINE_XML = pathlib.Path.home() / "tmp/reach/merged.xml"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREV_SUMMARY = pathlib.Path.home() / "tmp/covtool/reach/summary.json"

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]
TARGET_RE = re.compile(r"flex2\.compiler\.mxml\.")

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit import common, reachability  # noqa: E402


def normalize(text: str, work: pathlib.Path) -> tuple[str, str]:
    raw = text.replace("\r\n", "\n")
    raw = raw.replace(str(FLEX_HOME), "<FLEX_HOME>").replace(str(work), "<WORKDIR>")
    raw = raw.replace(str(ROOT), "<WORKSPACE>")
    raw = re.sub(r'mod="\d+"', 'mod="<MOD>"', raw)
    raw = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", raw)
    lines = [ln.rstrip() for ln in raw.split("\n")]
    norm = "\n".join(lines)
    while norm.endswith("\n\n"):
        norm = norm[:-1]
    if norm and not norm.endswith("\n"):
        norm += "\n"
    return raw, hashlib.sha256(norm.encode()).hexdigest()


def run(cmd: list[str], cwd: pathlib.Path, extra_env: dict[str, str], timeout: int = 300):
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    env.update(extra_env)
    proc = subprocess.run(
        cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout,
    )
    return (proc.returncode, proc.stdout.decode(errors="replace"),
            proc.stderr.decode(errors="replace"))


def jacoco(args: list[str]) -> None:
    subprocess.run([JAVA, "-jar", str(JACOCO / "lib/jacococli.jar"), *args], check=True)


def report(exec_path: pathlib.Path, csv_path: pathlib.Path, xml_path: pathlib.Path) -> None:
    cmd = ["report", str(exec_path)]
    for jar in CLASS_JARS:
        cmd += ["--classfiles", str(FLEX_HOME / "lib" / f"{jar}.jar")]
    sdk_src = ROOT / "apache-flex-sdk-4.16.1-src" / "modules"
    for module in SRC_ROOTS:
        cmd += ["--sourcefiles", str(sdk_src / module / "src/java")]
    cmd += ["--csv", str(csv_path), "--xml", str(xml_path)]
    jacoco(cmd)


def load_classes(path: pathlib.Path) -> dict[str, tuple[int, int, int, int]]:
    out: dict[str, tuple[int, int, int, int]] = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open()):
        if "CLASS" not in row:
            continue
        key = f"{row['PACKAGE']}.{row['CLASS']}"
        out[key] = (int(row["LINE_MISSED"]), int(row["LINE_COVERED"]),
                    int(row["BRANCH_MISSED"]), int(row["BRANCH_COVERED"]))
    return out


def file_lines(xml: pathlib.Path) -> dict[str, tuple[int, int]]:
    """Sum (missed, covered) JaCoCo lines per source file for in-scope MXML files."""
    class_to_source, source_lines = common.load_jacoco_xml(xml)
    by_file: dict[str, tuple[int, int]] = {}
    for (pkg, sf), lines in source_lines.items():
        pd = pkg.replace("/", ".")
        if not TARGET_RE.search(f"{pd}.{sf}"):
            continue
        missed = sum(1 for info in lines.values() if not info["covered"])
        covered = sum(1 for info in lines.values() if info["covered"])
        by_file[f"{pd}/{sf}"] = (missed, covered)
    return by_file


def load_gap_files(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open(), delimiter="\t"):
        key = f"{row['package']}/{row['sourcefile']}"
        out[key] = (int(row["missed_lines"]), int(row["covered_lines"]))
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--baseline-xml", type=pathlib.Path, default=DEFAULT_BASELINE_XML)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--previous-summary", type=pathlib.Path, default=DEFAULT_PREV_SUMMARY)
    ap.add_argument("--port-bin", type=pathlib.Path)
    ap.add_argument("--skip-toolkit", action="store_true")
    args = ap.parse_args()

    work_root, exec_root = args.out / "work", args.out / "exec"
    for d in (work_root, exec_root):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    env_cov = {
        "JACOCO_AGENT": str(agent), "JAVA_COV": JAVA,
        "FLEX_HOME": str(FLEX_HOME),
        "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
        "LC_ALL": "C",
    }

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs: list[dict] = []
    gaps: list[dict] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool, main_src = meta["id"], meta.get("tool", "mxmlc"), meta["main"]
        argv_extra = list(meta.get("extra_args", []))
        work = work_root / cid
        work.mkdir()
        for entry in case.iterdir():
            if entry.name == "case.json":
                continue
            if entry.is_dir():
                shutil.copytree(entry, work / entry.name)
            else:
                shutil.copy2(entry, work / entry.name)

        exec_dest = exec_root / f"{cid}.exec"
        row: dict = {"id": cid, "tool": tool, "args": argv_extra, "main": main_src,
                     "note": meta.get("note", "")}
        if tool != "mxmlc":
            row["error"] = f"unsupported tool {tool}"
            runs.append(row)
            continue
        cmd = [str(WRAPPER), str(exec_dest),
               f"-link-report={work / 'link-report.xml'}",
               f"-output={work / 'output.swf'}", *argv_extra, main_src]
        rc, so, se = run(cmd, work, env_cov)
        _, so_sha = normalize(so, work)
        se_raw, se_sha = normalize(se, work)
        row.update({"exit": rc, "stdout_sha256": so_sha,
                    "stderr_sha256": se_sha, "stderr": se_raw,
                    "exec": exec_dest.is_file()})
        runs.append(row)

        gap: dict = {"id": cid, "tool": tool, "args": argv_extra,
                     "reference_exit": rc, "reference_stderr_sha256": se_sha}
        if args.port_bin:
            port_argv = [f"-link-report={work / 'link-report.xml'}",
                         f"-output={work / 'output.swf'}", *argv_extra, main_src]
            prc, pso, pse = run([str(args.port_bin), *(["mxmlc"] if args.port_bin.stem == "ashworks-compat" else []), *port_argv], work,
                                {"FLEX_HOME": str(FLEX_HOME)})
            _, pso_sha = normalize(pso, work)
            pse_raw, pse_sha = normalize(pse, work)
            gap.update({"port_exit": prc, "port_stdout_sha256": pso_sha,
                        "port_stderr_sha256": pse_sha, "port_stderr": pse_raw,
                        "port_gap": prc != rc or pso_sha != so_sha or pse_sha != se_sha})
        else:
            gap["port_available"] = False
            gap["port_note"] = "port-bin not supplied; use --port-bin for an ashworks-compat (mxmlc) comparison"
        gaps.append(gap)
        print(f"{cid:26} exit={rc} exec={exec_dest.is_file()}", flush=True)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gaps))

    execs = sorted(p for p in exec_root.glob("*.exec") if p.is_file() and p.stat().st_size > 0)
    if not args.baseline_exec.is_file():
        raise SystemExit(f"baseline exec not found: {args.baseline_exec}")
    before_exec = args.out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    report(before_exec, args.out / "before.csv", args.out / "before.xml")
    merged = args.out / "merged.exec"
    jacoco(["merge", *(str(p) for p in [before_exec, *execs]), "--destfile", str(merged)])
    report(merged, args.out / "report.csv", args.out / "report.xml")

    before, after = load_classes(args.out / "before.csv"), load_classes(args.out / "report.csv")
    class_rows = []
    for key in sorted(set(before) | set(after)):
        if not TARGET_RE.search(key):
            continue
        bm, bc, bbm, bbc = before.get(key, (0, 0, 0, 0))
        am, ac, abm, abc = after.get(key, (0, 0, 0, 0))
        if (bm, bc, bbm, bbc) != (am, ac, abm, abc):
            class_rows.append({
                "class": key,
                "line_missed_before": bm, "line_missed_after": am,
                "line_covered_before": bc, "line_covered_after": ac,
                "branch_missed_before": bbm, "branch_missed_after": abm,
                "branch_covered_before": bbc, "branch_covered_after": abc,
            })

    before_files = file_lines(args.out / "before.xml")
    after_files = file_lines(args.out / "report.xml")
    file_rows = []
    for key in sorted(set(before_files) | set(after_files)):
        bm, bc = before_files.get(key, (0, 0))
        am, ac = after_files.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            file_rows.append({
                "file": key,
                "line_missed_before": bm, "line_missed_after": am,
                "line_covered_before": bc, "line_covered_after": ac,
            })

    result: dict = {
        "cases": len(cases), "execs": len(execs),
        "classes": class_rows, "files": file_rows,
    }
    print(f"\ncases: {len(cases)} execs: {len(execs)}")
    print(f"{'class':64} {'line missed':>14} {'line covered':>14}")
    for row in class_rows:
        print(f"{row['class']:64} {row['line_missed_before']:5}->{row['line_missed_after']:<8} "
              f"{row['line_covered_before']:5}->{row['line_covered_after']:<8}")
    print(f"\n{'source file':64} {'line missed':>14}")
    for row in file_rows:
        print(f"{row['file']:64} {row['line_missed_before']:5}->{row['line_missed_after']:<8}")

    if not args.skip_toolkit:
        if not args.reach_tsv.is_file():
            raise SystemExit(f"reach.tsv not found: {args.reach_tsv}")
        tb = args.out / "toolkit/baseline"
        ta = args.out / "toolkit/after"
        base_summary = reachability.build_gaps(
            args.reach_tsv, args.baseline_xml, tb, previous_summary=None)
        after_summary = reachability.build_gaps(
            args.reach_tsv, args.out / "report.xml", ta,
            previous_summary=args.previous_summary)
        bfiles = load_gap_files(tb / "missed-files.tsv")
        afiles = load_gap_files(ta / "missed-files.tsv")
        reachable_rows = []
        for key in sorted(set(bfiles) | set(afiles)):
            if not key.startswith("flex2.compiler.mxml"):
                continue
            bm, bc = bfiles.get(key, (0, 0))
            am, ac = afiles.get(key, (0, 0))
            if (bm, bc) != (am, ac):
                reachable_rows.append({
                    "file": key,
                    "missed_reachable_before": bm, "missed_reachable_after": am,
                    "covered_reachable_before": bc, "covered_reachable_after": ac,
                })
        result["toolkit"] = {
            "baseline": {k: base_summary[k] for k in (
                "reachable_lines", "covered_reachable_lines", "missed_reachable_lines",
                "reachable_coverage_pct", "reachable_branches_covered")},
            "after": {k: after_summary[k] for k in (
                "reachable_lines", "covered_reachable_lines", "missed_reachable_lines",
                "reachable_coverage_pct", "reachable_branches_covered")},
            "delta": after_summary.get("delta", {}),
            "files": reachable_rows,
        }
        print(f"\nToolkit reachable delta: {json.dumps(result['toolkit']['delta'])}")
        for row in reachable_rows:
            print(f"{row['file']:64} missed-reachable "
                  f"{row['missed_reachable_before']:5}->{row['missed_reachable_after']:<8}")

    (args.out / "delta.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"changed target classes: {len(class_rows)}; files: {len(file_rows)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
