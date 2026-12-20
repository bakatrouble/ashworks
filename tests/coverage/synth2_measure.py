"""Coverage-only synthetic binary/asset input runner (synth2 script).

Stages each case in tests/coverage/cases/synth2/, runs the reference
mxmlc/compc (stock CLI wrappers, as in tests/coverage/measure.sh) under the
JaCoCo agent over synthetic binary/asset inputs only (SWF/SWC fixtures,
image/audio/font byte assets, resource-bundle properties, prebuilt SWC
libraries), optionally runs the Rust port CLI with identical arguments,
merges the case execs with the reachability baseline exec and reports the
line/branch delta for the synth2 target families (flex2.compiler.media,
flex2.compiler.swc, flex2.compiler.i18n, flash.swf, flash.graphics,
flash.fonts, flash.svg, flex2.linker, flex2.tools PreLink/PostLink).

Also refreshes the reachability gap report against the baseline XML and the
new merged XML. No javac API probes and no Java-SDK-API drivers are used;
every case is a synthetic input file consumed through the stock CLI. No
fingerprints, masks, divergence tables or corpus harness files are read or
written; cases are coverage inputs only.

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
MXMLC_WRAP = ROOT / "tests/coverage/mxmlc-jacoco.sh"
COMPC_WRAP = ROOT / "tests/coverage/compc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/synth2"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_BASELINE_XML = pathlib.Path.home() / "tmp/reach/merged.xml"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREV_SUMMARY = pathlib.Path.home() / "tmp/covtool/reach/summary.json"

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]

CLASS_RE = re.compile(
    r"^(flex2\.compiler\.(media|swc|i18n)\.|flash\.(swf|graphics|fonts|svg)\.|"
    r"flex2\.linker\.|flex2\.tools\.(PreLink|PostLink))"
)
FILE_RE = CLASS_RE
GAP_RE = re.compile(
    r"^(flex2\.compiler\.(media|swc|i18n)/|flash\.(swf|graphics|fonts|svg)/|"
    r"flex2\.linker/|flex2\.tools\.(PreLink|PostLink)\.java)"
)

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit import common, reachability  # noqa: E402


def normalize(text: str, work: pathlib.Path) -> tuple[str, str]:
    raw = text.replace("\r\n", "\n")
    raw = raw.replace(str(FLEX_HOME), "<FLEX_HOME>").replace(str(work), "<WORKDIR>")
    raw = raw.replace(str(ROOT), "<WORKSPACE>")
    raw = re.sub(r'mod="\d+"', 'mod="<MOD>"', raw)
    raw = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", raw)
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
        src = sdk_src / module / "src/java"
        if src.is_dir():
            cmd += ["--sourcefiles", str(src)]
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
    class_to_source, source_lines = common.load_jacoco_xml(xml)
    by_file: dict[str, tuple[int, int]] = {}
    for (pkg, sf), lines in source_lines.items():
        pd = pkg.replace("/", ".")
        key = f"{pd}.{sf}"
        if not FILE_RE.search(key + ".java" if not key.endswith(".java") else key.replace("/", ".")):
            # keys are dotted-package/sourcefile; FILE_RE expects dotted class-ish
            if not FILE_RE.search(key):
                continue
        missed = sum(1 for info in lines.values() if not info["covered"])
        covered = sum(1 for info in lines.values() if info["covered"])
        by_file[key] = (missed, covered)
    return by_file


def load_gap_files(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open(), delimiter="\t"):
        key = f"{row['package']}/{row['sourcefile']}"
        out[key] = (int(row["missed_lines"]), int(row["covered_lines"]))
    return out


def stage(case: pathlib.Path, work: pathlib.Path, assets: pathlib.Path) -> None:
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    for entry in case.iterdir():
        if entry.name == "case.json":
            continue
        if entry.is_dir():
            shutil.copytree(entry, work / entry.name)
        else:
            shutil.copy2(entry, work / entry.name)
    if assets.is_dir():
        shutil.copytree(assets, work / "assets", dirs_exist_ok=True)


def mxmlc_argv(work: pathlib.Path, meta: dict) -> list[str]:
    return [f"-link-report={work / 'link-report.xml'}",
            f"-output={work / 'output.swf'}",
            *meta.get("extra_args", []), meta["main"]]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--baseline-xml", type=pathlib.Path, default=DEFAULT_BASELINE_XML)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--previous-summary", type=pathlib.Path, default=DEFAULT_PREV_SUMMARY)
    ap.add_argument("--port-bin", type=pathlib.Path, help="Rust ashworks-compat (mxmlc) binary")
    ap.add_argument("--port-compc", type=pathlib.Path, help="Rust ashworks-compat (compc) binary")
    ap.add_argument("--skip-toolkit", action="store_true")
    ap.add_argument("--only", nargs="*", help="case ids to run (default: all)")
    args = ap.parse_args()

    shutil.rmtree(args.out, ignore_errors=True)
    work_root, exec_root = args.out / "work", args.out / "exec"
    for d in (work_root, exec_root):
        d.mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    env_cov = {
        "JACOCO_AGENT": str(agent), "JAVA_COV": JAVA,
        "FLEX_HOME": str(FLEX_HOME),
        "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
        "LC_ALL": "C",
    }
    assets = args.cases_dir / "_assets"

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    if args.only:
        cases = [c for c in cases if json.loads((c / "case.json").read_text())["id"] in args.only]
    runs: list[dict] = []
    gaps: list[dict] = []
    all_execs: list[pathlib.Path] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta.get("tool", "mxmlc")
        work = work_root / cid
        stage(case, work, assets)
        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": bool(args.port_bin or args.port_compc)}
        steps = meta["steps"] if tool == "seq" else [meta]
        step_rows = []
        for si, step in enumerate(steps):
            stool = step.get("tool", tool if tool != "seq" else "mxmlc")
            dest = exec_root / (f"{cid}.exec" if len(steps) == 1 else f"{cid}-{si + 1}.exec")
            if stool == "mxmlc":
                cmd = [str(MXMLC_WRAP), str(dest), *mxmlc_argv(work, step)]
            elif stool == "compc":
                cmd = [str(COMPC_WRAP), str(dest), *step.get("args", [])]
            else:
                step_rows.append({"error": f"unsupported tool {stool}"})
                continue
            rc, so, se = run(cmd, work, env_cov)
            _, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            if dest.is_file() and dest.stat().st_size > 0:
                all_execs.append(dest)
            step_rows.append({"tool": stool, "exit": rc, "stdout_sha256": so_sha,
                              "stderr_sha256": se_sha, "stderr": se_raw,
                              "exec": dest.is_file()})
            print(f"{cid:28} step{si + 1} {stool:6} exit={rc} exec={dest.is_file()}", flush=True)
        if len(step_rows) == 1:
            row.update(step_rows[0])
        else:
            row["steps"] = step_rows
            row["exit"] = max((s.get("exit", 0) for s in step_rows), default=0)
        runs.append(row)

        # Port comparison (single-step cases only; seq mixes tools).
        if len(steps) != 1:
            gap["port_note"] = "multi-step case; no single port comparison"
        elif tool == "mxmlc" and args.port_bin:
            port_work = work_root / f"{cid}-port"
            stage(case, port_work, assets)
            pargv = mxmlc_argv(port_work, meta)
            prc, pso, pse = run([str(args.port_bin), *(["mxmlc"] if args.port_bin.stem == "ashworks-compat" else []), *pargv], port_work,
                                {"FLEX_HOME": str(FLEX_HOME), "LC_ALL": "C"})
            _, pso_sha = normalize(pso, port_work)
            pse_raw, pse_sha = normalize(pse, port_work)
            ref = step_rows[0]
            gap.update({"port_tool": "mxmlc", "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw,
                        "port_gap": (prc != ref.get("exit") or pso_sha != ref.get("stdout_sha256")
                                     or pse_sha != ref.get("stderr_sha256"))})
        elif tool == "compc" and args.port_compc:
            port_work = work_root / f"{cid}-port"
            stage(case, port_work, assets)
            prc, pso, pse = run([str(args.port_compc), *(["compc"] if args.port_compc.stem == "ashworks-compat" else []), *meta.get("args", [])], port_work,
                                {"FLEX_HOME": str(FLEX_HOME), "LC_ALL": "C"})
            _, pso_sha = normalize(pso, port_work)
            pse_raw, pse_sha = normalize(pse, port_work)
            ref = step_rows[0]
            gap.update({"port_tool": "compc", "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw,
                        "port_gap": (prc != ref.get("exit") or pso_sha != ref.get("stdout_sha256")
                                     or pse_sha != ref.get("stderr_sha256"))})
        else:
            gap["port_note"] = "no port binary supplied for this tool"
        if step_rows:
            gap["reference_exit"] = step_rows[0].get("exit")
            gap["reference_stderr"] = step_rows[0].get("stderr", "")
        gaps.append(gap)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gaps))

    execs = sorted(p for p in all_execs if p.is_file() and p.stat().st_size > 0)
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
        if not CLASS_RE.search(key):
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
    print(f"{'class':60} {'line missed':>14} {'line covered':>14}")
    for row in class_rows:
        print(f"{row['class']:60} {row['line_missed_before']:5}->{row['line_missed_after']:<8} "
              f"{row['line_covered_before']:5}->{row['line_covered_after']:<8}")
    print(f"\n{'source file':60} {'line missed':>14}")
    for row in file_rows:
        print(f"{row['file']:60} {row['line_missed_before']:5}->{row['line_missed_after']:<8}")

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
            if not GAP_RE.search(key):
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
            print(f"{row['file']:60} missed-reachable "
                  f"{row['missed_reachable_before']:5}->{row['missed_reachable_after']:<8}")

    (args.out / "delta.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"changed target classes: {len(class_rows)}; files: {len(file_rows)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
