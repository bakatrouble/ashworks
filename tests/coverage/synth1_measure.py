"""Coverage-only synthetic source-input script runner (synth1).

Stages each case in tests/coverage/cases/synth1/, runs the reference
mxmlc/compc/asc stock CLI under the JaCoCo agent, optionally runs the
corresponding Rust CLI with identical arguments, merges the case execs
with the cumulative baseline and reports the JaCoCo line/branch delta
plus the toolkit reachable-line delta. No javac probes and no Java SDK
API drivers are used; every case is a synthetic source-text compiler
input (AS3/MXML/CSS/FXG/config XML) passed to a stock CLI.

Tools: mxmlc, compc, asc, mxmlc-seq (same mxmlc argv twice in one
workdir; per-pass execs), mxmlc-noflexlib (direct mxmlc.jar launch
without the wrapper's +flexlib arg; meta app_home).

The toolkit gap report is refreshed against both the baseline XML and
the new merged XML so the reachable in-scope delta is reproducible.
No Rust behavior, fingerprints, masks, divergence tables or corpus
harness files are read or written; cases are coverage inputs only.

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
WRAPPER_MXMLC = ROOT / "tests/coverage/mxmlc-jacoco.sh"
WRAPPER_COMPC = ROOT / "tests/coverage/compc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/synth1"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/synth1-baseline/merged.exec"
DEFAULT_BASELINE_XML = pathlib.Path.home() / "tmp/synth1-baseline/before.xml"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREV_SUMMARY = (
    pathlib.Path.home() / "tmp/synth1-baseline/toolkit-before/summary.json"
)

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]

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
    """Sum (missed, covered) JaCoCo lines per source file (all files)."""
    _class_to_source, source_lines = common.load_jacoco_xml(xml)
    by_file: dict[str, tuple[int, int]] = {}
    for (pkg, sf), lines in source_lines.items():
        pd = pkg.replace("/", ".")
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
    ap.add_argument("--port-bin", type=pathlib.Path, help="Rust ashworks-compat (mxmlc) for observed gaps")
    ap.add_argument("--port-compc", type=pathlib.Path, help="Rust ashworks-compat (compc) for observed gaps")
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

    def mxmlc_cmd(exec_dest: pathlib.Path, argv: list[str]) -> list[str]:
        return [str(WRAPPER_MXMLC), str(exec_dest), *argv]

    def asc_cmd(exec_dest: pathlib.Path, argv: list[str]) -> list[str]:
        return [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                "-ea", f"-Dapplication.home={FLEX_HOME}", "-Xms32m", "-Xmx384m",
                "-jar", str(FLEX_HOME / "lib/asc.jar"), *argv]

    def noflexlib_cmd(exec_dest: pathlib.Path, argv: list[str], app_home: bool) -> list[str]:
        cmd = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
               "-Xmx384m", "-Dsun.io.useCanonCaches=false",
               "-Djava.util.Arrays.useLegacyMergeSort=true"]
        if app_home:
            cmd.append(f"-Dapplication.home={FLEX_HOME}")
        cmd += ["-jar", str(FLEX_HOME / "lib/mxmlc.jar"), *argv]
        return cmd

    def build_cmds(meta: dict, work: pathlib.Path, cid: str):
        """Return (list of (cmd, exec_dest, port_argv_or_None), port_tool_name)."""
        tool = meta.get("tool", "mxmlc")
        out_cmds = []
        if tool in ("mxmlc", "mxmlc-seq", "mxmlc-noflexlib"):
            main_src = meta.get("main")
            argv_extra = list(meta.get("extra_args", []))
            if meta.get("bare"):
                port_argv = list(argv_extra)
            else:
                port_argv = [f"-link-report={work / 'link-report.xml'}",
                             f"-output={work / 'output.swf'}", *argv_extra]
                if main_src:
                    port_argv.append(main_src)
            passes = int(meta.get("passes", 2 if tool == "mxmlc-seq" else 1))
            for p in range(1, passes + 1):
                exec_dest = exec_root / (f"{cid}.exec" if passes == 1
                                         else f"{cid}-p{p}.exec")
                if tool == "mxmlc-noflexlib":
                    cmd = noflexlib_cmd(exec_dest, port_argv, bool(meta.get("app_home", True)))
                else:
                    cmd = mxmlc_cmd(exec_dest, port_argv)
                out_cmds.append((cmd, exec_dest, port_argv))
            return out_cmds, "mxmlc"
        if tool == "compc":
            argv = list(meta.get("args", []))
            exec_dest = exec_root / f"{cid}.exec"
            return [( [str(WRAPPER_COMPC), str(exec_dest), *argv], exec_dest, argv)], "compc"
        if tool == "asc":
            argv_extra = list(meta.get("extra_args", []))
            main_src = meta.get("main")
            argv = [*argv_extra, *([main_src] if main_src else [])]
            exec_dest = exec_root / f"{cid}.exec"
            return [(asc_cmd(exec_dest, argv), exec_dest, None)], "asc"
        return [], tool

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs: list[dict] = []
    gaps: list[dict] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta.get("tool", "mxmlc")
        work = work_root / cid
        work.mkdir()
        for entry in case.iterdir():
            if entry.name == "case.json":
                continue
            if entry.is_dir():
                shutil.copytree(entry, work / entry.name)
            else:
                shutil.copy2(entry, work / entry.name)

        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": False,
                     "port_note": "no Rust parity check unless --port-bin/--port-compc supplied"}

        # Optional pre-steps (e.g. compc producing a SWC in the workdir).
        pre_ok = True
        for step in meta.get("pre_steps", []):
            step_meta = {"tool": step.get("tool", "compc"), "args": step.get("args", []),
                         "main": step.get("main"), "extra_args": step.get("extra_args", [])}
            step_cmds, _ = build_cmds(step_meta, work, f"{cid}-pre")
            for cmd, exec_dest, _pa in step_cmds:
                rc, _so, se = run(cmd, work, env_cov)
                row.setdefault("pre_steps", []).append(
                    {"tool": step_meta["tool"], "exit": rc, "exec": exec_dest.is_file()})
                if rc != 0:
                    pre_ok = False

        cmds, port_kind = build_cmds(meta, work, cid)
        if not cmds:
            row["error"] = f"unsupported tool {tool}"
            runs.append(row)
            gaps.append(gap)
            continue

        ref_results = []
        for cmd, exec_dest, _pa in cmds:
            rc, so, se = run(cmd, work, env_cov)
            _so_raw, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            ref_results.append((rc, so_sha, se_sha, se_raw, exec_dest.is_file()))
        rc, so_sha, se_sha, se_raw = ref_results[-1][:4]
        row.update({"exit": rc,
                    "pass_exits": [r[0] for r in ref_results],
                    "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw, "pre_ok": pre_ok,
                    "exec": all(r[4] for r in ref_results)})
        runs.append(row)

        gap.update({"reference_exit": rc, "reference_pass_exits": [r[0] for r in ref_results],
                    "reference_stdout_sha256": so_sha,
                    "reference_stderr_sha256": se_sha})
        port = None
        if port_kind == "mxmlc":
            port = args.port_bin
        elif port_kind == "compc":
            port = args.port_compc
        if port:
            _cmd0, _exec0, port_argv = cmds[0]
            port_results = []
            for _ in cmds:
                try:
                    prc, pso, pse = run([str(port), *([port_kind] if port.stem == "ashworks-compat" else []), *port_argv], work,
                                        {"FLEX_HOME": str(FLEX_HOME), "LC_ALL": "C"})
                except subprocess.TimeoutExpired:
                    port_results.append((-1, "", "", "timeout after 300s"))
                    break
                _, pso_sha = normalize(pso, work)
                pse_raw, pse_sha = normalize(pse, work)
                port_results.append((prc, pso_sha, pse_sha, pse_raw))
            prc, pso_sha, pse_sha, pse_raw = port_results[-1]
            gap.update({"port_available": True, "port_tool": port.name,
                        "port_exit": prc,
                        "port_pass_exits": [r[0] for r in port_results],
                        "port_stdout_sha256": pso_sha,
                        "port_stderr_sha256": pse_sha, "port_stderr": pse_raw,
                        "port_gap": prc != rc or pso_sha != so_sha or pse_sha != se_sha})
        gaps.append(gap)
        print(f"{cid:28} tool={tool:14} exit={rc} exec={row['exec']}", flush=True)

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
    # jacococli merge appends to an existing destfile: remove stale output
    # so a rerun into the same --out directory stays reproducible.
    merged.unlink(missing_ok=True)
    jacoco(["merge", *(str(p) for p in [before_exec, *execs]), "--destfile", str(merged)])
    report(merged, args.out / "report.csv", args.out / "report.xml")

    before, after = load_classes(args.out / "before.csv"), load_classes(args.out / "report.csv")
    class_rows = []
    for key in sorted(set(before) | set(after)):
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
            previous_summary=args.previous_summary if args.previous_summary.is_file() else None)
        bfiles = load_gap_files(tb / "missed-files.tsv")
        afiles = load_gap_files(ta / "missed-files.tsv")
        reachable_rows = []
        for key in sorted(set(bfiles) | set(afiles)):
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
        delta = result["toolkit"]["delta"]
        print(f"\nToolkit reachable delta: {json.dumps(delta)}")
        for row in reachable_rows:
            print(f"{row['file']:64} missed-reachable "
                  f"{row['missed_reachable_before']:5}->{row['missed_reachable_after']:<8}")

    (args.out / "delta.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"changed classes: {len(class_rows)}; files: {len(file_rows)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
