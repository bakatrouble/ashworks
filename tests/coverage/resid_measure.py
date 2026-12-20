"""Coverage-only residual SWC/compiler/ASC/tools/SWF/FXG case runner.

Stages each case in tests/coverage/cases/resid/, runs the reference Java
compc/mxmlc or a javac probe under the JaCoCo agent, merges the case execs
with the reachability baseline exec, and reports class-level and source-file
line deltas for the residual files named in docs/workflow/resid-coverage.md.
Optionally records a Rust port view purely as an observed port gap -- nothing
in the Rust tree is read or changed.

Also refreshes the reachability gap report twice (baseline XML and the new
merged XML) so the toolkit reachable delta is reproducible.

No fingerprints, masks, divergence tables or corpus harness files are read or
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

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
COMPC_WRAPPER = ROOT / "tests/coverage/compc-jacoco.sh"
MXMLC_WRAPPER = ROOT / "tests/coverage/mxmlc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/resid"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREV_SUMMARY = pathlib.Path.home() / "tmp/covtool/reach/summary.json"
SDK_SRC = ROOT / "apache-flex-sdk-4.16.1-src"

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]

# (package with dots, simple class/source name).  Both the JaCoCo CSV class
# rows and the XML sourcefile rows are filtered by these exact names; nested
# classes and inner-source rows that share the simple name are included too.
TARGETS = [
    ("flex2.compiler.swc.zip", "ZipEntry"),
    ("flex2.compiler.swc.zip", "AsiExtraField"),
    ("flex2.compiler.swc.zip", "ExtraFieldUtils"),
    ("flex2.compiler.swc.catalog", "CatalogReader"),
    ("flex2.compiler.swc", "SwcCache"),
    ("flex2.compiler.swc", "SwcGroup"),
    ("flex2.compiler.swc", "SwcLibrary"),
    ("flex2.compiler", "ResourceBundlePath"),
    ("flex2.compiler", "CompilerBenchmarkHelper"),
    ("flex2.compiler", "ResourceContainer"),
    ("flex2.compiler", "FileSpec"),
    ("flex2.compiler", "SourceList"),
    ("macromedia.asc.util", "NumberUsage"),
    ("macromedia.asc.util", "BitSet"),
    ("macromedia.asc.embedding.avmplus", "RuntimeConstants"),
    ("macromedia.asc.embedding", "CompilerHandler"),
    ("macromedia.asc.semantics", "ObjectValueWrapper"),
    ("macromedia.asc.parser", "UseRoundingNode"),
    ("flex2.tools", "Tool"),
    ("flex2.tools", "VersionInfo"),
    ("flash.util", "IntMapLRUCache"),
    ("flash.util", "IntMap"),
    ("flash.swf.tags", "DefineText"),
    ("flash.swf.tags", "DefineFont4"),
    ("flash.swf.tags", "DefineFont1"),
    ("flash.swf.tags", "PlaceObject"),
    ("flash.swf.builder.tags", "FontBuilder"),
    ("com.adobe.internal.fxg.dom", "RectNode"),
    ("com.adobe.internal.fxg.dom", "GroupDefinitionNode"),
    ("com.adobe.internal.fxg.dom", "GroupNode"),
    ("macromedia.asc.embedding.avmplus", "InstanceBuilder"),
    ("macromedia.asc.embedding.avmplus", "GlobalBuilder"),
    ("macromedia.asc.embedding.avmplus", "ClassBuilder"),
    ("macromedia.asc.embedding.avmplus", "Features"),
    ("macromedia.asc.parser", "StatementListNode"),
    ("macromedia.asc.parser", "AttributeListNode"),
    ("macromedia.asc.util", "Multinames"),
    ("macromedia.asc.util", "ProfileController"),
    ("macromedia.asc.util", "Names"),
    ("macromedia.asc.util", "ContextStatics"),
    ("macromedia.asc.semantics", "Slot"),
    ("macromedia.asc.semantics", "ObjectValue"),
    ("macromedia.asc.semantics", "ParameterizedName"),
]


def _alt(parts, suffix=""):
    return "|".join(re.escape(p) + "\\." + re.escape(n) + suffix
                    for p, n in parts)


CLASS_RE = re.compile("^(" + _alt(TARGETS, "(?:\\$.*)?") + ")$")
FILE_RE = re.compile("^(" + _alt(TARGETS, "\\.java") + ")$")
GAP_RE = re.compile("^(" + "|".join(
    re.escape(p) + "/" + re.escape(n) + "\\.java" for p, n in TARGETS
) + ")$")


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
    from toolkit import common
    class_to_source, source_lines = common.load_jacoco_xml(xml)
    del class_to_source
    by_file: dict[str, tuple[int, int]] = {}
    for (pkg, sf), lines in source_lines.items():
        key = f"{pkg.replace('/', '.')}.{sf}"
        if not FILE_RE.search(key):
            continue
        by_file[key] = (sum(1 for i in lines.values() if not i["covered"]),
                        sum(1 for i in lines.values() if i["covered"]))
    return by_file


def load_gap_files(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open(), delimiter="\t"):
        key = f"{row['package']}/{row['sourcefile']}"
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
        src, dest = assets / name, work / name
        if not src.exists():
            continue
        if src.is_dir():
            shutil.copytree(src, dest, dirs_exist_ok=True)
        else:
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dest)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--previous-summary", type=pathlib.Path, default=DEFAULT_PREV_SUMMARY)
    ap.add_argument("--port-compc", type=pathlib.Path)
    ap.add_argument("--port-mxmlc", type=pathlib.Path)
    ap.add_argument("--port-swf-inspect", type=pathlib.Path)
    ap.add_argument("--javac", default="javac")
    ap.add_argument("--skip-toolkit", action="store_true")
    args = ap.parse_args()

    # Always start from a fresh output tree: jacococli merge appends to an
    # existing destfile, so a reused merged.exec would double-count.
    shutil.rmtree(args.out, ignore_errors=True)
    work_root, exec_root = args.out / "work", args.out / "exec"
    for d in (work_root, exec_root):
        d.mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    lib_cp = str(FLEX_HOME / "lib" / "*")
    env_cov = {
        "JACOCO_AGENT": str(agent), "JAVA_COV": JAVA, "LC_ALL": "C",
        "FLEX_HOME": str(FLEX_HOME),
        "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
    }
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
        outputs: list[str] = []

        def compc_step(argv: list[str], suffix: str, before_cmd: str | None = None):
            if before_cmd:
                subprocess.run(before_cmd, shell=True, cwd=work, check=True,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            dest = exec_root / f"{cid}{suffix}.exec"
            rc, so, se = run([str(COMPC_WRAPPER), str(dest), *argv], work, env_cov)
            _, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            if dest.is_file() and dest.stat().st_size > 0:
                execs.append(dest)
            return {"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw, "exec": dest.is_file()}

        def mxmlc_step(argv: list[str], suffix: str, main: str | None,
                       before_cmd: str | None = None):
            if before_cmd:
                subprocess.run(before_cmd, shell=True, cwd=work, check=True,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            dest = exec_root / f"{cid}{suffix}.exec"
            cmd = [str(MXMLC_WRAPPER), str(dest),
                   f"-link-report={work / 'link-report.xml'}",
                   f"-output={work / 'output.swf'}", *argv]
            if main:
                cmd.append(main)
            rc, so, se = run(cmd, work, env_cov)
            _, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            if dest.is_file() and dest.stat().st_size > 0:
                execs.append(dest)
            return {"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw, "exec": dest.is_file()}

        if tool == "compc":
            argv = meta["args"]
            row.update(compc_step(argv, ""))
            outputs += [a.split("=", 1)[1] for a in argv if a.startswith("-output=")]
        elif tool == "mxmlc":
            argv, main = meta.get("args", []), meta.get("main")
            row.update(mxmlc_step(argv, "", main))
        elif tool in ("compc-seq", "mxmlc-seq"):
            steps = []
            for i, step in enumerate(meta["steps"]):
                if tool == "compc-seq":
                    r = compc_step(step["args"], f"-{i + 1}", step.get("before"))
                else:
                    r = mxmlc_step(step["args"], f"-{i + 1}", step.get("main"),
                                   step.get("before"))
                r["args"] = step["args"]
                steps.append(r)
            row["steps"] = steps
            row["exit"] = max((s["exit"] for s in steps), default=0)
            outputs += [a.split("=", 1)[1] for a in meta["steps"][-1]["args"]
                        if a.startswith("-output=")]
        elif tool == "javac-probe":
            helper = meta["helper"]
            prc, _, pse = run([args.javac, "--release", "8", "-nowarn", "-cp", lib_cp, helper],
                              work, {})
            row["javac_exit"] = prc
            if prc != 0:
                row["error"] = pse.strip().splitlines()[-1] if pse.strip() else "javac failed"
                runs.append(row)
                gap["error"] = row["error"]
                gaps.append(gap)
                continue
            dest = exec_root / f"{cid}.exec"
            rc, so, se = run(
                [JAVA, f"-javaagent:{agent}=destfile={dest},append=false",
                 "-cp", f".:{lib_cp}", pathlib.Path(helper).stem, *meta.get("tool_args", [])],
                work, {"LC_ALL": "C"},
            )
            _, so_sha = normalize(so, work)
            se_raw, se_sha = normalize(se, work)
            if dest.is_file() and dest.stat().st_size > 0:
                execs.append(dest)
            row.update({"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                        "stderr": se_raw, "exec": dest.is_file()})
        else:
            row["error"] = f"unknown tool {tool}"
            runs.append(row)
            gap["error"] = row["error"]
            gaps.append(gap)
            continue

        gap.update({"reference_exit": row.get("exit"),
                    "reference_stdout_sha256": row.get("stdout_sha256"),
                    "reference_stderr_sha256": row.get("stderr_sha256")})
        port_bin = None
        port_name = None
        if tool in ("compc", "compc-seq") and args.port_compc:
            port_bin, port_name = args.port_compc, "compc"
        elif tool in ("mxmlc", "mxmlc-seq") and args.port_mxmlc:
            port_bin, port_name = args.port_mxmlc, "mxmlc"
        if port_bin:
            port_work = work_root / f"{cid}-port"
            stage(case, port_work, assets, meta)
            pargs = (meta["args"] if tool == "compc" else
                     meta["steps"][-1]["args"] if tool == "compc-seq" else
                     ([*meta.get("args", []), meta.get("main")] if meta.get("main") else meta.get("args", []))
                     if tool == "mxmlc" else
                     ([*meta["steps"][-1]["args"], meta["steps"][-1].get("main")]
                      if meta["steps"][-1].get("main") else meta["steps"][-1]["args"]))
            prc, pso, pse = run([str(port_bin), *([port_name] if port_bin.stem == "ashworks-compat" else []), *pargs], port_work,
                                {"FLEX_HOME": str(FLEX_HOME), "LC_ALL": "C"})
            _, pso_sha = normalize(pso, port_work)
            pse_raw, pse_sha = normalize(pse, port_work)
            gap.update({"port_tool": port_name, "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw,
                        "port_gap": (prc != row.get("exit")
                                     or pso_sha != row.get("stdout_sha256")
                                     or pse_sha != row.get("stderr_sha256"))})
            if args.port_swf_inspect:
                for out_name in outputs:
                    swc = port_work / out_name
                    if swc.is_dir() or not swc.is_file():
                        continue
                    irc, iso, ise = run([str(args.port_swf_inspect), "swc", "dump", str(swc)],
                                        port_work, {})
                    _, iso_sha = normalize(iso, port_work)
                    ise_raw, ise_sha = normalize(ise, port_work)
                    gap.update({"port_inspect_exit": irc,
                                "port_inspect_stdout_sha256": iso_sha,
                                "port_inspect_stderr_sha256": ise_sha,
                                "port_inspect_stderr": ise_raw})
        else:
            gap["port_note"] = ("no Rust API counterpart for this probe"
                                if tool == "javac-probe" else
                                "port binary not supplied; use --port-compc/--port-mxmlc")

        runs.append(row)
        gaps.append(gap)
        print(f"{cid:24} tool={tool:12} exit={row.get('exit')} execs={len(execs)}", flush=True)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gaps))

    if not args.baseline_exec.is_file():
        raise SystemExit(f"baseline exec not found: {args.baseline_exec}")
    before_exec = args.out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    report(before_exec, args.out / "before.csv", args.out / "before.xml")
    execs = sorted(p for p in exec_root.glob("*.exec") if p.is_file() and p.stat().st_size > 0)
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
            class_rows.append({"class": key,
                               "line_missed_before": bm, "line_missed_after": am,
                               "line_covered_before": bc, "line_covered_after": ac,
                               "branch_missed_before": bbm, "branch_missed_after": abm,
                               "branch_covered_before": bbc, "branch_covered_after": abc})

    before_files = file_lines(args.out / "before.xml")
    after_files = file_lines(args.out / "report.xml")
    file_rows = []
    for key in sorted(set(before_files) | set(after_files)):
        bm, bc = before_files.get(key, (0, 0))
        am, ac = after_files.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            file_rows.append({"file": key,
                              "line_missed_before": bm, "line_missed_after": am,
                              "line_covered_before": bc, "line_covered_after": ac})

    result: dict = {"cases": len(cases), "execs": len(execs),
                    "classes": class_rows, "files": file_rows}
    print(f"\ncases: {len(cases)} execs: {len(execs)}")
    print(f"{'class':60} {'line missed':>14} {'line covered':>14}")
    for r in class_rows:
        print(f"{r['class']:60} {r['line_missed_before']:5}->{r['line_missed_after']:<8} "
              f"{r['line_covered_before']:5}->{r['line_covered_after']:<8}")
    print(f"\n{'source file':60} {'line missed':>14}")
    for r in file_rows:
        print(f"{r['file']:60} {r['line_missed_before']:5}->{r['line_missed_after']:<8}")

    if not args.skip_toolkit:
        if not args.reach_tsv.is_file():
            raise SystemExit(f"reach.tsv not found: {args.reach_tsv}")
        from toolkit import reachability
        tb, ta = args.out / "toolkit/baseline", args.out / "toolkit/after"
        base_summary = reachability.build_gaps(args.reach_tsv, args.out / "before.xml",
                                               tb, previous_summary=None)
        after_summary = reachability.build_gaps(args.reach_tsv, args.out / "report.xml",
                                                ta, previous_summary=args.previous_summary)
        bfiles = load_gap_files(tb / "missed-files.tsv")
        afiles = load_gap_files(ta / "missed-files.tsv")
        reachable_rows = []
        for key in sorted(set(bfiles) | set(afiles)):
            if not GAP_RE.search(key):
                continue
            bm, bc = bfiles.get(key, (0, 0))
            am, ac = afiles.get(key, (0, 0))
            if (bm, bc) != (am, ac):
                reachable_rows.append({"file": key,
                                       "missed_reachable_before": bm,
                                       "missed_reachable_after": am,
                                       "covered_reachable_before": bc,
                                       "covered_reachable_after": ac})
        result["toolkit"] = {
            "baseline": {k: base_summary[k] for k in (
                "reachable_lines", "covered_reachable_lines", "missed_reachable_lines",
                "reachable_coverage_pct", "reachable_branches_covered")},
            "after": {k: after_summary[k] for k in (
                "reachable_lines", "covered_reachable_lines", "missed_reachable_lines",
                "reachable_coverage_pct", "reachable_branches_covered")},
            "files": reachable_rows,
        }
        print("\ntoolkit reachable gap (target files):")
        for r in reachable_rows:
            print(f"{r['file']:60} {r['missed_reachable_before']:5}->{r['missed_reachable_after']:<8}")

    (args.out / "delta.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"changed target classes: {len(class_rows)} files: {len(file_rows)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
