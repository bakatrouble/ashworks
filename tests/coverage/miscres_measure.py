"""Coverage-only misc-residual case runner: Java reference JaCoCo exec + Rust port gaps.

Stages each case in tests/coverage/cases/miscres/, runs the reference Java
tool or a javac probe over the residual misc SDK APIs under the JaCoCo
agent, merges the case execs with the reachability baseline exec, and reports
class- and source-file-level line deltas for the miscres families.

Optionally records the Rust ashworks-compat (mxmlc) view of each mxmlc case purely as an
observed port gap -- nothing in the Rust tree is read or changed.

No fingerprints, masks, divergence tables, corpus indexes or blessed corpus
files are read or written; cases are coverage inputs only.

# /// script
# requires-python = ">=3.11"
# ///
"""
from __future__ import annotations

import argparse
import csv
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit import common  # noqa: E402

DEFAULT_CASES = common.ROOT / "tests/coverage/cases/miscres"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_BASELINE_XML = pathlib.Path.home() / "tmp/reach/merged.xml"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
DEFAULT_PREVIOUS = pathlib.Path.home() / "tmp/covtool/reach/summary.json"
DEFAULT_ABC = pathlib.Path(
    "/home/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/"
    "swfasm-0.2.0/vendor/asc/playerglobal.abc"
)
TOOLKIT = common.ROOT / "tests/coverage/coverage_toolkit.py"

# Target classes, by internal (dotted) name prefix. Every class in these
# families is reported in delta.json / file_delta.json.
TARGET_RE = re.compile(
    r"(flex2\.compiler\.mxml\.builder\.(RemoteObjectBuilder|InlineComponentBuilder|"
    r"HTTPServiceBuilder|ServiceRequestBuilder)|"
    r"flex2\.linker\.(CULinkable|ConsoleApplication)|"
    r"flex2\.compiler\.media\.(PBJTranscoder|JPEGTranscoder|LosslessImageTranscoder|"
    r"XMLTranscoder|DataTranscoder)|"
    r"flash\.util\.(StringJoiner|Base64)|"
    r"flash\.graphics\.images\.(LosslessImage|JPEGImage)|"
    r"flash\.swf\.(SwfFormatException|Tag|SwfUtils)|"
    r"flex2\.compiler\.swc\.(SwcPathResolver|Digest)|"
    r"flex2\.compiler\.as3\.binding\.(ArrayElementWatcher|InterfaceInfo|DataBindingInfo)|"
    r"flex2\.compiler\.as3\.reflect\.Variable|"
    r"flex2\.compiler\.mxml\.(InvalidStateSpecificValue|InvalidStateAttributeUsage|Token)|"
    r"flash\.css\.(StyleCondition|StyleRule|StyleSheet)|"
    r"flash\.fonts\.FontSet|"
    r"macromedia\.asc\.util\.(StringPrintWriter|IntegerPool|DenselyPackedDecimal|NumericConversions)|"
    r"macromedia\.asc\.util\.graph\.|"
    r"flex2\.compiler\.util\.graph\.(Edge|DependencyGraph)|"
    r"flex2\.compiler\.util\.(LineNumberMap|MxmlCommentUtil|MultiNameMap|QNameSet|MimeMappings|URLPathResolver)|"
    r"flex2\.compiler\.common\.PathResolver|"
    r"flex2\.compiler\.config\.SystemPropertyConfigurator|"
    r"flex2\.compiler\.as3\.managed\.ManagedClassInfo|"
    r"macromedia\.asc\.semantics\.(QName|MetaData)|"
    r"macromedia\.asc\.parser\.LiteralBooleanNode)"
)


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
    out: dict[str, str] = {}
    if not xml_path.is_file():
        return out
    root = ET.parse(xml_path).getroot()
    for cls in root.iter("class"):
        sf = cls.get("sourcefilename")
        if sf:
            out[cls.get("name", "").replace("/", ".")] = sf
    return out


def by_sourcefile(classes: dict[str, tuple[int, int]],
                  cmap: dict[str, str]) -> dict[str, tuple[int, int]]:
    out: dict[str, list[int]] = {}
    for key, (m, c) in classes.items():
        sf = cmap.get(key)
        if not sf:
            continue
        pair = out.setdefault(sf, [0, 0])
        pair[0] += m
        pair[1] += c
    return {k: (v[0], v[1]) for k, v in out.items()}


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


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--baseline-xml", type=pathlib.Path, default=DEFAULT_BASELINE_XML)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--previous-summary", type=pathlib.Path, default=DEFAULT_PREVIOUS)
    ap.add_argument("--import-abc", type=pathlib.Path, default=DEFAULT_ABC,
                    help="playerglobal.abc imported by asc cases")
    ap.add_argument("--port-bin", type=pathlib.Path,
                    help="Rust ashworks-compat (mxmlc) binary; observed port view only")
    ap.add_argument("--javac", default="javac")
    ap.add_argument("--gaps-out", type=pathlib.Path,
                    help="recompute reachability gaps here via coverage_toolkit.py gaps")
    args = ap.parse_args()

    out = args.out
    for sub in ("work", "exec"):
        shutil.rmtree(out / sub, ignore_errors=True)
        (out / sub).mkdir(parents=True, exist_ok=True)

    env = {
        "PLAYERGLOBAL_HOME": str(common.FLEX_HOME / "frameworks/libs/player"),
        "LC_ALL": "C",
    }
    os.environ["PLAYERGLOBAL_HOME"] = env["PLAYERGLOBAL_HOME"]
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
                     "port_note": "no Rust counterpart for Java API probe"}

        if tool == "javac-probe":
            helper = meta["helper"]
            prc, _, pse = common.run_cmd(
                [args.javac, "--release", "8", "-nowarn", "-cp", lib_cp, helper], work)
            row["javac_exit"] = prc
            if prc != 0:
                row["error"] = pse.strip().splitlines()[-1] if pse.strip() else "javac failed"
                runs.append(row); gaps.append(gap)
                print(f"{cid:20} JAVAC FAILED: {pse.strip().splitlines()[-1] if pse.strip() else ''}", flush=True)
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
        elif tool == "mxmlc":
            cmd = [str(common.WRAPPER), str(dest),
                   f"-link-report={work / 'link-report.xml'}",
                   f"-output={work / 'output.swf'}",
                   *meta.get("extra_args", []), meta["main"]]
            rc, so, se = common.run_cmd(
                cmd, work, {**env, "JACOCO_AGENT": str(agent), "JAVA_COV": common.JAVA_COV})
            row["args"] = cmd[2:]
        elif tool == "asdoc":
            cmd = [common.JAVA_COV, f"-javaagent:{agent}=destfile={dest},append=false",
                   "-Xmx512m", "-Dsun.io.useCanonCaches=false",
                   "-jar", str(common.FLEX_HOME / "lib" / "asdoc.jar"),
                   f"+flexlib={common.FLEX_HOME / 'frameworks'}",
                   f"-source-path={work}", f"-doc-sources={work}",
                   f"-output={work / 'out'}", *meta.get("extra_args", [])]
            rc, so, se = common.run_cmd(cmd, work, {**env, "LC_ALL": "C"})
            row["args"] = cmd[3:]
        else:
            row["error"] = f"unknown tool {tool}"
            runs.append(row); gaps.append(gap)
            continue

        _, so_sha = common.normalize(so, work)
        se_raw, se_sha = common.normalize(se, work)
        if dest.is_file() and dest.stat().st_size > 0:
            execs.append(dest)
        row.update({"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "stderr": se_raw[:800], "exec": dest.is_file()})
        gap.update({"reference_exit": rc, "reference_stdout_sha256": so_sha,
                    "reference_stderr_sha256": se_sha})

        if args.port_bin and tool == "mxmlc":
            port_work = out / "work" / f"{cid}-port"
            stage(case, port_work)
            pargs = [str(args.port_bin), *(["mxmlc"] if args.port_bin.stem == "ashworks-compat" else []), *row["args"]]
            prc, pso, pse = common.run_cmd(pargs, port_work, env)
            _, pso_sha = common.normalize(pso, port_work)
            pse_raw, pse_sha = common.normalize(pse, port_work)
            gap.update({"port_tool": "mxmlc", "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw[:800],
                        "port_gap": prc != rc or pso_sha != so_sha or pse_sha != se_sha})
            row["port_exit"] = prc
            row["port_gap"] = gap["port_gap"]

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
    print(f"{'class':60} {'line missed':>14} {'line covered':>14}")
    for key in sorted(set(before) | set(after)):
        if not TARGET_RE.search(key):
            continue
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            changed.append({"class": key, "line_missed_before": bm,
                            "line_missed_after": am, "line_covered_before": bc,
                            "line_covered_after": ac})
            print(f"{key:60} {bm:5}->{am:<8} {bc:5}->{ac:<8}")
    (out / "delta.json").write_text(json.dumps(changed, indent=2) + "\n")

    bf = by_sourcefile(before, cmap)
    af = by_sourcefile(after, cmap)
    files = []
    for sf in sorted(set(bf) | set(af)):
        if not any(TARGET_RE.search(k) and v == sf for k, v in cmap.items()):
            continue
        bm, bc = bf.get(sf, (0, 0))
        am, ac = af.get(sf, (0, 0))
        if (bm, bc) != (am, ac):
            files.append({"sourcefile": sf, "line_missed_before": bm,
                          "line_missed_after": am, "line_covered_before": bc,
                          "line_covered_after": ac})
    (out / "file_delta.json").write_text(json.dumps(files, indent=2) + "\n")
    print("\nper-source-file missed before -> after:")
    for f in files:
        print(f"  {f['sourcefile']:40} {f['line_missed_before']:4}->"
              f"{f['line_missed_after']:<4} covered {f['line_covered_before']:4}->"
              f"{f['line_covered_after']:<4}")

    if args.gaps_out:
        cmd = [sys.executable, str(TOOLKIT), "gaps", "--reach-tsv", str(args.reach_tsv),
               "--xml", str(out / "report.xml"), "--out-dir", str(args.gaps_out),
               "--previous-summary", str(args.previous_summary)]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        if proc.returncode != 0:
            print(f"WARN: gaps recompute failed: {proc.stderr.strip()[:300]}",
                  file=sys.stderr)
        summary = args.gaps_out / "summary.json"
        if summary.is_file():
            s = json.loads(summary.read_text())
            print("\ntoolkit reachable:",
                  f"covered={s.get('covered_reachable_lines')}",
                  f"missed={s.get('missed_reachable_lines')}",
                  f"pct={s.get('reachable_coverage_pct')}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
