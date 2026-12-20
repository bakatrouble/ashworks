"""Coverage-only synth3 lane runner.

Stages each case in tests/coverage/cases/synth3/, runs the reference
tool under the JaCoCo agent, optionally runs the Rust port CLI with
identical arguments (mxmlc/compc cases only, in a fresh port workdir),
merges the case execs with the cumulative baseline exec (synth1-final +
synth2-run6 merged, see docs/workflow/synth3-coverage.md), and reports
the JaCoCo class/file delta plus the toolkit reachable-line delta.

Tools: javac-probe (compile helper with `javac --release 8`, run its
main class `class_name` under the agent over the SDK jars), mxmlc,
compc, asc (stock asc.jar under the agent). No Rust behavior,
fingerprints, masks, divergence tables or corpus harness files are
read or written; cases are coverage inputs only.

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
FLEX_HOME = pathlib.Path(os.environ.get(
    "FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin")))
JACOCO = pathlib.Path(os.environ.get(
    "JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16"))
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
WRAPPER_MXMLC = ROOT / "tests/coverage/mxmlc-jacoco.sh"
WRAPPER_COMPC = ROOT / "tests/coverage/compc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/synth3"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/synth3-baseline/merged.exec"
DEFAULT_BASELINE_XML = pathlib.Path.home() / "tmp/synth3-baseline/before.xml"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREV_SUMMARY = (
    pathlib.Path.home() / "tmp/synth3-baseline/toolkit-before/summary.json")

CLASS_JARS = ["mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
              "flex-messaging-common", "copylocale", "digest", "fcsh",
              "optimizer", "swcdepends"]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit import common, reachability  # noqa: E402


def normalize(text: str, work: pathlib.Path) -> tuple[str, str]:
    raw = text.replace("\r\n", "\n")
    raw = raw.replace(str(FLEX_HOME), "<FLEX_HOME>")
    raw = raw.replace(str(work), "<WORKDIR>")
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


def run(cmd, cwd, extra_env, timeout=300):
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    env.update(extra_env)
    proc = subprocess.run(cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          timeout=timeout)
    return (proc.returncode, proc.stdout.decode(errors="replace"),
            proc.stderr.decode(errors="replace"))


def jacoco(args) -> None:
    subprocess.run([JAVA, "-jar", str(JACOCO / "lib/jacococli.jar"), *args],
                   check=True)


def report(exec_path, csv_path, xml_path) -> None:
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


def load_classes(path):
    out = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open()):
        if "CLASS" not in row:
            continue
        key = f"{row['PACKAGE']}.{row['CLASS']}"
        out[key] = (int(row["LINE_MISSED"]), int(row["LINE_COVERED"]),
                    int(row["BRANCH_MISSED"]), int(row["BRANCH_COVERED"]))
    return out


def file_lines(xml):
    _c2s, source_lines = common.load_jacoco_xml(xml)
    by_file = {}
    for (pkg, sf), lines in source_lines.items():
        key = f"{pkg.replace('/', '.')}/{sf}"
        by_file[key] = (sum(1 for i in lines.values() if not i["covered"]),
                        sum(1 for i in lines.values() if i["covered"]))
    return by_file


def load_gap_files(path):
    out = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open(), delimiter="\t"):
        out[f"{row['package']}/{row['sourcefile']}"] = (
            int(row["missed_lines"]), int(row["covered_lines"]))
    return out


def playerglobal_abc() -> str:
    fixed = str(
        pathlib.Path.home()
        / ".cargo/registry/src/index.crates.io-1949cf8c6b5b557f/swfasm-0.2.0/vendor/asc/playerglobal.abc"
    )
    hits = sorted((pathlib.Path.home() / ".cargo/registry/src").glob(
        "*/swfasm-0.2.0/vendor/asc/playerglobal.abc"))
    for h in hits:
        return str(h)
    return fixed


def stage(case, work):
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True, exist_ok=True)
    for entry in case.iterdir():
        if entry.name == "case.json":
            continue
        if entry.is_dir():
            shutil.copytree(entry, work / entry.name)
        else:
            shutil.copy2(entry, work / entry.name)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path,
                    default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--baseline-xml", type=pathlib.Path,
                    default=DEFAULT_BASELINE_XML)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--previous-summary", type=pathlib.Path,
                    default=DEFAULT_PREV_SUMMARY)
    ap.add_argument("--port-bin", type=pathlib.Path,
                    help="Rust ashworks-compat (mxmlc) for observed gaps")
    ap.add_argument("--port-compc", type=pathlib.Path,
                    help="Rust ashworks-compat (compc) for observed gaps")
    ap.add_argument("--javac", default="javac")
    ap.add_argument("--only", nargs="*", help="case ids to run (default: all)")
    ap.add_argument("--skip-toolkit", action="store_true")
    args = ap.parse_args()

    out = args.out
    for sub in ("work", "exec"):
        shutil.rmtree(out / sub, ignore_errors=True)
        (out / sub).mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    lib_cp = str(FLEX_HOME / "lib" / "*")
    env_cov = {"JACOCO_AGENT": str(agent), "JAVA_COV": JAVA,
               "FLEX_HOME": str(FLEX_HOME),
               "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
               "LC_ALL": "C"}

    cases = sorted(p for p in args.cases_dir.iterdir()
                   if (p / "case.json").is_file())
    if args.only:
        cases = [c for c in cases
                 if json.loads((c / "case.json").read_text())["id"] in args.only]

    runs, gaps, execs = [], [], []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta.get("tool", "mxmlc")
        work = out / "work" / cid
        stage(case, work)
        dest = out / "exec" / f"{cid}.exec"
        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": False,
                     "port_note": "no Rust counterpart for Java API probe"}
        port_argv = None

        if tool == "javac-probe":
            helper = meta["helper"]
            prc, _pso, pse = run([args.javac, "--release", "8", "-nowarn",
                                  "-cp", lib_cp, "-d", ".", helper],
                                 work, {"LC_ALL": "C"})
            row["javac_exit"] = prc
            if prc != 0:
                row["error"] = pse.strip().splitlines()[-1] if pse.strip() \
                    else "javac failed"
                runs.append(row); gaps.append(gap)
                print(f"{cid:28} JAVAC FAILED: {row['error']}", flush=True)
                continue
            tool_args = [str(a).replace("{WORK}", str(work))
                         for a in meta.get("tool_args", [])]
            for asset in meta.get("assets", []):
                tool_args.append(str(work / "assets" / asset))
            rc, so, se = run([JAVA,
                              f"-javaagent:{agent}=destfile={dest},append=false",
                              "-ea", "-cp", f".:{lib_cp}",
                              meta["class_name"], *tool_args],
                             work, {"LC_ALL": "C"})
        elif tool == "mxmlc":
            argv = [f"-link-report={work / 'link-report.xml'}",
                    f"-output={work / 'output.swf'}",
                    *meta.get("extra_args", [])]
            if meta.get("main"):
                argv.append(meta["main"])
            port_argv = argv
            rc, so, se = run([str(WRAPPER_MXMLC), str(dest), *argv],
                             work, env_cov)
        elif tool == "compc":
            argv = list(meta.get("args", []))
            port_argv = argv
            rc, so, se = run([str(WRAPPER_COMPC), str(dest), *argv],
                             work, env_cov)
        elif tool == "asc":
            argv = [str(a).replace("{FLEX_HOME}", str(FLEX_HOME))
                    .replace("{PLAYERGLOBAL_ABC}", playerglobal_abc())
                    for a in meta.get("extra_args", [])]
            if meta.get("main"):
                argv.append(meta["main"])
            rc, so, se = run([JAVA,
                              f"-javaagent:{agent}=destfile={dest},append=false",
                              "-ea", f"-Dapplication.home={FLEX_HOME}",
                              "-Xms32m", "-Xmx384m", "-jar",
                              str(FLEX_HOME / "lib/asc.jar"), *argv],
                             work, env_cov)
        else:
            row["error"] = f"unknown tool {tool}"
            runs.append(row); gaps.append(gap)
            continue

        _, so_sha = normalize(so, work)
        se_raw, se_sha = normalize(se, work)
        if dest.is_file() and dest.stat().st_size > 0:
            execs.append(dest)
        row.update({"exit": rc, "stdout_sha256": so_sha,
                    "stderr_sha256": se_sha, "stderr": se_raw[:2000],
                    "exec": dest.is_file()})
        gap.update({"reference_exit": rc, "reference_stdout_sha256": so_sha,
                    "reference_stderr_sha256": se_sha,
                    "reference_stderr": se_raw[:2000]})

        port = args.port_bin if tool == "mxmlc" else (
            args.port_compc if tool == "compc" else None)
        if port and port_argv is not None:
            port_work = out / "work" / f"{cid}-port"
            stage(case, port_work)
            if tool == "mxmlc":
                pargv = [f"-link-report={port_work / 'link-report.xml'}",
                         f"-output={port_work / 'output.swf'}",
                         *meta.get("extra_args", [])]
                if meta.get("main"):
                    pargv.append(meta["main"])
            else:
                pargv = port_argv
            try:
                prc, pso, pse = run([str(port), *([tool] if port.stem == "ashworks-compat" else []), *pargv], port_work,
                                    {"FLEX_HOME": str(FLEX_HOME),
                                     "LC_ALL": "C"})
            except subprocess.TimeoutExpired:
                prc, pso, pse = -1, "", "timeout"
            _, pso_sha = normalize(pso, port_work)
            pse_raw, pse_sha = normalize(pse, port_work)
            gap.update({"port_available": True, "port_tool": port.name,
                        "port_exit": prc, "port_stdout_sha256": pso_sha,
                        "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw[:2000],
                        "port_gap": prc != rc or pso_sha != so_sha
                        or pse_sha != se_sha})
            row["port_exit"] = prc
            row["port_gap"] = gap["port_gap"]
        runs.append(row); gaps.append(gap)
        print(f"{cid:28} tool={tool:12} exit={rc} exec={dest.is_file()}",
              flush=True)

    (out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(g, sort_keys=True) + "\n" for g in gaps))

    if not args.baseline_exec.is_file():
        raise SystemExit(f"baseline exec not found: {args.baseline_exec}")
    before_exec = out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    report(before_exec, out / "before.csv", out / "before.xml")
    merged = out / "merged.exec"
    merged.unlink(missing_ok=True)  # jacococli merge appends
    jacoco(["merge", *(str(p) for p in [before_exec, *execs]),
            "--destfile", str(merged)])
    report(merged, out / "report.csv", out / "report.xml")

    before = load_classes(out / "before.csv")
    after = load_classes(out / "report.csv")
    class_rows = []
    for key in sorted(set(before) | set(after)):
        bm, bc, bbm, bbc = before.get(key, (0, 0, 0, 0))
        am, ac, abm, abc = after.get(key, (0, 0, 0, 0))
        if (bm, bc, bbm, bbc) != (am, ac, abm, abc):
            class_rows.append({
                "class": key, "line_missed_before": bm,
                "line_missed_after": am, "line_covered_before": bc,
                "line_covered_after": ac, "branch_missed_before": bbm,
                "branch_missed_after": abm, "branch_covered_before": bbc,
                "branch_covered_after": abc})
    bf, af = file_lines(out / "before.xml"), file_lines(out / "report.xml")
    file_rows = []
    for key in sorted(set(bf) | set(af)):
        bm, bc = bf.get(key, (0, 0))
        am, ac = af.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            file_rows.append({"file": key, "line_missed_before": bm,
                              "line_missed_after": am,
                              "line_covered_before": bc,
                              "line_covered_after": ac})
    result: dict = {"cases": len(cases), "execs": len(execs),
                    "classes": class_rows, "files": file_rows}
    print(f"\ncases: {len(cases)} execs: {len(execs)}")
    for r in class_rows:
        print(f"{r['class']:64} {r['line_missed_before']:5}->"
              f"{r['line_missed_after']:<8} {r['line_covered_before']:5}->"
              f"{r['line_covered_after']:<8}")
    print("\nsource files (raw missed):")
    for r in file_rows:
        print(f"{r['file']:64} {r['line_missed_before']:5}->"
              f"{r['line_missed_after']:<8}")

    if not args.skip_toolkit:
        if not args.reach_tsv.is_file():
            raise SystemExit(f"reach.tsv not found: {args.reach_tsv}")
        tb, ta = out / "toolkit/baseline", out / "toolkit/after"
        base_summary = reachability.build_gaps(
            args.reach_tsv, args.baseline_xml, tb, previous_summary=None)
        after_summary = reachability.build_gaps(
            args.reach_tsv, out / "report.xml", ta,
            previous_summary=args.previous_summary
            if args.previous_summary.is_file() else None)
        bfiles = load_gap_files(tb / "missed-files.tsv")
        afiles = load_gap_files(ta / "missed-files.tsv")
        reachable_rows = []
        for key in sorted(set(bfiles) | set(afiles)):
            bm, bc = bfiles.get(key, (0, 0))
            am, ac = afiles.get(key, (0, 0))
            if (bm, bc) != (am, ac):
                reachable_rows.append({
                    "file": key, "missed_reachable_before": bm,
                    "missed_reachable_after": am,
                    "covered_reachable_before": bc,
                    "covered_reachable_after": ac})
        result["toolkit"] = {
            "baseline": {k: base_summary[k] for k in (
                "reachable_lines", "covered_reachable_lines",
                "missed_reachable_lines", "reachable_coverage_pct",
                "reachable_branches_covered")},
            "after": {k: after_summary[k] for k in (
                "reachable_lines", "covered_reachable_lines",
                "missed_reachable_lines", "reachable_coverage_pct",
                "reachable_branches_covered")},
            "delta": after_summary.get("delta", {}),
            "files": reachable_rows}
        print(f"\nToolkit reachable delta: "
              f"{json.dumps(result['toolkit']['delta'])}")
        for r in reachable_rows:
            print(f"{r['file']:64} missed-reachable "
                  f"{r['missed_reachable_before']:5}->"
                  f"{r['missed_reachable_after']:<8}")

    (out / "delta.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"changed classes: {len(class_rows)}; files: {len(file_rows)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
