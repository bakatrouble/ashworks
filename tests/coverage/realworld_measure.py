"""Coverage-only real-world multi-file application/library case runner.

Stages each case in tests/coverage/cases/realworld/, runs the reference
mxmlc/compc under the JaCoCo agent (a two-stage case may build a SWC with a
`before` command), merges the case execs with the *raw reachability* baseline
exec and reports JaCoCo line/branch deltas plus a toolkit reachable-gap delta.
Per-case deltas are written alongside the aggregate delta.

This is a coverage input runner only: no fingerprints, masks, divergence
tables, corpus harness files or Rust sources are read or changed. Port
binaries, when supplied, are run purely to record observed gaps.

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
MXMLC_WRAPPER = ROOT / "tests/coverage/mxmlc-jacoco.sh"
COMPC_WRAPPER = ROOT / "tests/coverage/compc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/realworld"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREV_SUMMARY = pathlib.Path.home() / "tmp/covtool/reach/summary.json"
SDK_SRC = ROOT / "apache-flex-sdk-4.16.1-src"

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
    sdk_src = SDK_SRC / "modules"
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
    from toolkit import common as _common
    class_to_source, source_lines = _common.load_jacoco_xml(xml)
    del class_to_source
    by_file: dict[str, tuple[int, int]] = {}
    for (pkg, sf), lines in source_lines.items():
        key = f"{pkg.replace('/', '.')}.{sf}"
        by_file[key] = (sum(1 for i in lines.values() if not i["covered"]),
                        sum(1 for i in lines.values() if i["covered"]))
    return by_file


def load_gap_files(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open(), delimiter="\t"):
        key = f"{row['package'].replace('/', '.')}.{row['sourcefile']}"
        out[key] = (int(row["missed_lines"]), int(row["covered_lines"]))
    return out


def stage(case: pathlib.Path, work: pathlib.Path, assets: pathlib.Path,
          meta: dict | None = None) -> None:
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    for entry in case.iterdir():
        if entry.name == "case.json":
            continue
        if entry.is_dir():
            shutil.copytree(entry, work / entry.name)
        else:
            shutil.copy2(entry, work / entry.name)
    for name in (meta or {}).get("assets", []):
        src, dest = assets / name, work / "assets" / name
        if not src.exists():
            continue
        if src.is_dir():
            shutil.copytree(src, dest, dirs_exist_ok=True)
        else:
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dest)


def class_delta(before_csv: pathlib.Path, after_csv: pathlib.Path) -> list[dict]:
    before, after = load_classes(before_csv), load_classes(after_csv)
    rows = []
    for key in sorted(set(before) | set(after)):
        bm, bc, bbm, bbc = before.get(key, (0, 0, 0, 0))
        am, ac, abm, abc = after.get(key, (0, 0, 0, 0))
        if (bm, bc, bbm, bbc) != (am, ac, abm, abc):
            rows.append({"class": key,
                         "line_missed_before": bm, "line_missed_after": am,
                         "line_covered_before": bc, "line_covered_after": ac,
                         "branch_missed_before": bbm, "branch_missed_after": abm,
                         "branch_covered_before": bbc, "branch_covered_after": abc})
    return rows


def file_delta(before_xml: pathlib.Path, after_xml: pathlib.Path) -> list[dict]:
    before, after = file_lines(before_xml), file_lines(after_xml)
    rows = []
    for key in sorted(set(before) | set(after)):
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            rows.append({"file": key,
                         "line_missed_before": bm, "line_missed_after": am,
                         "line_covered_before": bc, "line_covered_after": ac})
    return rows


def toolkit_delta(work_dir: pathlib.Path, reach_tsv: pathlib.Path,
                  before_xml: pathlib.Path, after_xml: pathlib.Path) -> dict:
    tb, ta = work_dir / "toolkit-before", work_dir / "toolkit-after"
    bs = reachability.build_gaps(reach_tsv, before_xml, tb, previous_summary=None)
    af = reachability.build_gaps(reach_tsv, after_xml, ta, previous_summary=None)
    bfiles, afiles = load_gap_files(tb / "missed-files.tsv"), load_gap_files(ta / "missed-files.tsv")
    rows = []
    for key in sorted(set(bfiles) | set(afiles)):
        bm, bc = bfiles.get(key, (0, 0))
        am, ac = afiles.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            rows.append({"file": key,
                         "missed_reachable_before": bm, "missed_reachable_after": am,
                         "covered_reachable_before": bc, "covered_reachable_after": ac})
    keys = ("reachable_lines", "covered_reachable_lines", "missed_reachable_lines",
            "reachable_coverage_pct", "reachable_branches_covered")
    return {"baseline": {k: bs[k] for k in keys},
            "after": {k: af[k] for k in keys},
            "files": rows}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--port-mxmlc", type=pathlib.Path)
    ap.add_argument("--port-compc", type=pathlib.Path)
    ap.add_argument("--skip-toolkit", action="store_true")
    args = ap.parse_args()

    # Fresh output tree: jacococli merge appends to an existing destfile.
    shutil.rmtree(args.out, ignore_errors=True)
    work_root, exec_root = args.out / "work", args.out / "exec"
    exec_root.mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    env_cov = {
        "JACOCO_AGENT": str(agent), "JAVA_COV": JAVA,
        "FLEX_HOME": str(FLEX_HOME),
        "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
        "LC_ALL": "C",
    }
    env_plain = {k: v for k, v in env_cov.items() if k != "JACOCO_AGENT"}
    assets = args.cases_dir / "assets"

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs: list[dict] = []
    gaps: list[dict] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta["tool"]
        work = work_root / cid
        stage(case, work, assets, meta)
        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": False}
        execs: list[pathlib.Path] = []

        before_cmd = meta.get("before", "")
        if before_cmd:
            subst = {
                "{compc}": str(COMPC_WRAPPER),
                "{mxmlc}": str(MXMLC_WRAPPER),
                "{execlib}": str(exec_root / f"{cid}-lib.exec"),
                "{execmain}": str(exec_root / f"{cid}-main.exec"),
                "{work}": str(work),
            }
            cmd = before_cmd
            for k, v in subst.items():
                cmd = cmd.replace(k, v)
            benv = dict(os.environ)
            benv.pop("DISPLAY", None)
            benv.update(env_plain)
            proc = subprocess.run(cmd, shell=True, cwd=work, env=benv,
                                  stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, timeout=300)
            prc, pse = proc.returncode, proc.stderr.decode(errors="replace")
            row["before_exit"] = prc
            row["before_stderr"] = pse.strip()

        def mxmlc_step(argv: list[str], main: str | None, suffix: str,
                       env: dict[str, str] | None = None):
            dest = exec_root / f"{cid}{suffix}.exec"
            cmd = [str(MXMLC_WRAPPER), str(dest),
                   f"-link-report={work / 'link-report.xml'}",
                   f"-output={work / 'output.swf'}", *argv]
            if main:
                cmd.append(main)
            rc, so, se = run(cmd, work, env or env_cov)
            _, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            if dest.is_file() and dest.stat().st_size > 0:
                execs.append(dest)
            return {"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw, "exec": dest.is_file()}

        def compc_step(argv: list[str], suffix: str):
            dest = exec_root / f"{cid}{suffix}.exec"
            rc, so, se = run([str(COMPC_WRAPPER), str(dest), *argv], work, env_cov)
            _, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            if dest.is_file() and dest.stat().st_size > 0:
                execs.append(dest)
            return {"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw, "exec": dest.is_file()}

        if tool == "mxmlc":
            row.update(mxmlc_step(meta.get("args", []), meta.get("main"), ""))
        elif tool == "compc":
            row.update(compc_step(meta.get("args", []), ""))
        elif tool == "mxmlc-seq":
            steps = []
            for i, step in enumerate(meta["steps"]):
                r = mxmlc_step(step.get("args", []), step.get("main"), f"-{i + 1}")
                r["args"] = step.get("args", [])
                steps.append(r)
            row["steps"] = steps
            row["exit"] = max((s["exit"] for s in steps), default=0)
        else:
            row["error"] = f"unknown tool {tool}"
            runs.append(row)
            gaps.append(gap)
            continue

        gap.update({"reference_exit": row.get("exit"),
                    "reference_stdout_sha256": row.get("stdout_sha256"),
                    "reference_stderr_sha256": row.get("stderr_sha256")})
        port_bin = args.port_compc if tool == "compc" else args.port_mxmlc
        if port_bin:
            port_work = work_root / f"{cid}-port"
            stage(case, port_work, assets, meta)
            pargs = (meta.get("args", []) + ([meta["main"]] if meta.get("main") else [])
                     if tool == "mxmlc" else
                     meta.get("args", []))
            prc, pso, pse = run([str(port_bin), *([tool] if port_bin.stem == "ashworks-compat" else []), *pargs], port_work,
                                {"FLEX_HOME": str(FLEX_HOME), "LC_ALL": "C"})
            _, pso_sha = normalize(pso, port_work)
            pse_raw, pse_sha = normalize(pse, port_work)
            gap.update({"port_tool": port_bin.name, "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw,
                        "port_gap": (prc != row.get("exit")
                                     or pso_sha != row.get("stdout_sha256")
                                     or pse_sha != row.get("stderr_sha256"))})
        else:
            gap["port_note"] = "port binary not supplied; use --port-mxmlc/--port-compc"

        runs.append(row)
        gaps.append(gap)
        print(f"{cid:22} tool={tool:10} exit={row.get('exit')} execs={len(execs)}", flush=True)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gaps))

    if not args.baseline_exec.is_file():
        raise SystemExit(f"baseline exec not found: {args.baseline_exec}")
    before_exec = args.out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    report(before_exec, args.out / "before.csv", args.out / "before.xml")

    result: dict = {
        "cases": len(cases),
        "baseline_exec": str(args.baseline_exec),
        "aggregate": {},
        "per_case": {},
    }

    # Aggregate: baseline + all case execs.
    all_execs = sorted(p for p in exec_root.glob("*.exec") if p.is_file() and p.stat().st_size > 0)
    merged = args.out / "merged.exec"
    jacoco(["merge", *(str(p) for p in [before_exec, *all_execs]), "--destfile", str(merged)])
    report(merged, args.out / "report.csv", args.out / "report.xml")
    agg: dict = {"execs": len(all_execs),
                 "classes": class_delta(args.out / "before.csv", args.out / "report.csv"),
                 "files": file_delta(args.out / "before.xml", args.out / "report.xml")}
    if not args.skip_toolkit:
        agg["toolkit"] = toolkit_delta(args.out / "aggregate", args.reach_tsv,
                                       args.out / "before.xml", args.out / "report.xml")
    result["aggregate"] = agg

    # Per-case: baseline + that case's execs only.
    for case in cases:
        cid = json.loads((case / "case.json").read_text())["id"]
        cexecs = sorted(exec_root.glob(f"{cid}*.exec"))
        cdir = args.out / "cases" / cid
        cdir.mkdir(parents=True, exist_ok=True)
        cmerged = cdir / "merged.exec"
        jacoco(["merge", *(str(p) for p in [before_exec, *cexecs]), "--destfile", str(cmerged)])
        creport = cdir / "report.xml"
        report(cmerged, cdir / "report.csv", creport)
        entry: dict = {"execs": len(cexecs),
                       "classes": class_delta(args.out / "before.csv", cdir / "report.csv"),
                       "files": file_delta(args.out / "before.xml", creport)}
        if not args.skip_toolkit:
            entry["toolkit"] = toolkit_delta(cdir, args.reach_tsv,
                                             args.out / "before.xml", creport)
        result["per_case"][cid] = entry

    (args.out / "delta.json").write_text(json.dumps(result, indent=2) + "\n")

    def show(label: str, entry: dict) -> None:
        tk = entry.get("toolkit", {})
        b, a = tk.get("baseline", {}), tk.get("after", {})
        if b and a:
            print(f"{label}: reachable {b['covered_reachable_lines']}->{a['covered_reachable_lines']} "
                  f"({b['reachable_coverage_pct']:.2f}%->{a['reachable_coverage_pct']:.2f}%), "
                  f"missed {b['missed_reachable_lines']}->{a['missed_reachable_lines']}, "
                  f"branches {b['reachable_branches_covered']}->{a['reachable_branches_covered']}")
        top = sorted(entry["files"], key=lambda r: -(r["line_missed_before"] - r["line_missed_after"]))[:8]
        for r in top:
            d = r["line_missed_before"] - r["line_missed_after"]
            print(f"    {r['file']:62} missed {r['line_missed_before']:5}->{r['line_missed_after']:<5} (-{d})")

    show("AGGREGATE", agg)
    for cid, entry in result["per_case"].items():
        show(cid, entry)
    print(f"changed classes: {len(agg['classes'])}; files: {len(agg['files'])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
