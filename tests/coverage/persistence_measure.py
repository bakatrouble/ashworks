"""Coverage-only driver/session/persistence case runner.

Runs each case in tests/coverage/cases/persistence/ through the binary
reference compiler under the JaCoCo agent and, optionally, through a port
ashworks-compat (mxmlc) with identical arguments.  A case is a directory with a
``case.json`` and one or more source files; ``passes`` describes one or more
compiler invocations against the same staged workdir, so incremental-cache
write (pass 1) and reuse (pass 2) can both be measured.

No fingerprints, masks, divergence tables, area indexes or blessed corpus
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

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from toolkit import common  # noqa: E402

DEFAULT_CASES = common.ROOT / "tests/coverage/cases/persistence"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
DEFAULT_REACH_TSV = pathlib.Path.home() / "tmp/covtool/reach-work/reach.tsv"
TOOLKIT = common.ROOT / "tests/coverage/coverage_toolkit.py"
TARGET_RE = re.compile(
    r"(CompilerAPI|PersistenceStore|SourceList|SourcePath|ResourceBundlePath|"
    r"FileSpec|CompilationUnit|SwcChecksums|Source$|SourcePathBase|ResourceContainer)"
)


def apply_mutations(work: pathlib.Path, mutate: dict) -> None:
    for rel, content in (mutate.get("write") or {}).items():
        target = work / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    for rel in mutate.get("delete") or []:
        (work / rel).unlink(missing_ok=True)
    for rel in mutate.get("touch") or []:
        target = work / rel
        if target.is_file():
            os.utime(target, None)
    for rel in mutate.get("truncate") or []:
        target = work / rel
        if target.is_file():
            target.write_bytes(b"")


def stage(case_dir: pathlib.Path, work: pathlib.Path, assets: pathlib.Path) -> None:
    shutil.rmtree(work, ignore_errors=True)
    common.copy_case_inputs(case_dir, work)
    if assets.is_dir():
        shutil.copytree(assets, work / "assets", dirs_exist_ok=True)
    lib = work / "assets/libRsl.swc"
    if lib.is_file() and not (work / "libs").exists():
        (work / "libs").mkdir()
        shutil.copy2(lib, work / "libs/libRsl.swc")


def pass_argv(meta: dict, spec: dict, work: pathlib.Path, port: bool) -> list[str]:
    argv: list[str] = []
    if not meta.get("bare", False):
        argv += [f"-link-report={work / 'link-report.xml'}", f"-output={work / 'output.swf'}"]
    argv += list(spec.get("args", []))
    main = spec.get("main")
    if isinstance(main, list):
        argv += list(main)
    elif main:
        argv.append(main)
    return argv


def load_class_csv(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out: dict[str, tuple[int, int]] = {}
    if not path.is_file():
        return out
    with path.open() as fh:
        for row in csv.DictReader(fh):
            if "CLASS" not in row:
                continue
            key = f"{row['PACKAGE']}.{row['CLASS']}"
            out[key] = (int(row["LINE_MISSED"]), int(row["LINE_COVERED"]))
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--port-bin", type=pathlib.Path)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--reach-tsv", type=pathlib.Path, default=DEFAULT_REACH_TSV)
    ap.add_argument("--gaps-out", type=pathlib.Path,
                    help="recompute reachability gaps here via coverage_toolkit.py gaps")
    ap.add_argument("--no-baseline", action="store_true",
                    help="do not merge the baseline exec (measure cases alone)")
    args = ap.parse_args()

    out = args.out
    for sub in ("work", "port-work", "exec"):
        shutil.rmtree(out / sub, ignore_errors=True)
        (out / sub).mkdir(parents=True, exist_ok=True)

    env = {"PLAYERGLOBAL_HOME": str(common.FLEX_HOME / "frameworks/libs/player"), "LC_ALL": "C"}
    os.environ["PLAYERGLOBAL_HOME"] = env["PLAYERGLOBAL_HOME"]

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    assets = args.cases_dir / "assets"
    run_rows, gap_rows, execs = [], [], []
    for case_dir in cases:
        meta = json.loads((case_dir / "case.json").read_text())
        cid = meta["id"]
        work = out / "work" / cid
        stage(case_dir, work, assets)
        port_work = out / "port-work" / cid
        if args.port_bin:
            stage(case_dir, port_work, assets)
        for i, spec in enumerate(meta.get("passes", []), 1):
            mut = dict(spec.get("mutate") or {})
            for key in ("write", "delete", "touch", "truncate"):
                if key in spec:
                    mut[key] = spec[key]
            apply_mutations(work, mut)
            if args.port_bin:
                apply_mutations(port_work, mut)
            argv = pass_argv(meta, spec, work, port=False)
            dest = out / "exec" / f"{cid}-{i}.exec"
            rc, so, se = common.run_cmd(
                [str(common.WRAPPER), str(dest), *argv], cwd=work,
                extra_env={**env, "JACOCO_AGENT": str(common.JACOCO / "lib/jacocoagent.jar"),
                           "JAVA_COV": common.JAVA_COV},
            )
            if dest.is_file():
                execs.append(dest)
            _raw, so_sha = common.normalize(so, work)
            se_raw, se_sha = common.normalize(se, work)
            row = {"id": cid, "pass": i, "args": spec.get("args", []), "main": spec.get("main"),
                   "exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                   "note": meta.get("note", "")}
            if args.port_bin:
                pargv = pass_argv(meta, spec, port_work, port=True)
                prc, pso, pse = common.run_cmd(
                    [str(args.port_bin), *(["mxmlc"] if args.port_bin.stem == "ashworks-compat" else []), *pargv], cwd=port_work,
                    extra_env={"FLEX_HOME": str(common.FLEX_HOME), "LC_ALL": "C"},
                )
                _praw, pso_sha = common.normalize(pso, port_work)
                pse_raw, pse_sha = common.normalize(pse, port_work)
                row.update({"port_exit": prc, "port_stdout_sha256": pso_sha,
                            "port_stderr_sha256": pse_sha,
                            "port_gap": prc != rc or pso_sha != so_sha or pse_sha != se_sha,
                            "port_stderr": pse_raw[:400]})
                gap_rows.append({"id": cid, "pass": i, "args": spec.get("args", []),
                                 "reference_exit": rc, "reference_stderr_sha256": se_sha,
                                 "port_exit": prc, "port_stderr_sha256": pse_sha,
                                 "port_gap": row["port_gap"], "port_stderr": pse_raw})
            run_rows.append(row)
            print(f"{cid:22} pass {i}: exit={rc} "
                  + (f"port_exit={row.get('port_exit')} gap={row.get('port_gap')} " if args.port_bin else "")
                  + f"exec={dest.is_file()}", flush=True)

    (out / "runs.jsonl").write_text("".join(json.dumps(r, sort_keys=True) + "\n" for r in run_rows))
    if args.port_bin:
        (out / "port_gaps.jsonl").write_text(
            "".join(json.dumps(r, sort_keys=True) + "\n" for r in gap_rows)
        )

    base_execs = [] if args.no_baseline else [args.baseline_exec]
    merged = out / "merged.exec"
    common.jacoco_merge([*base_execs, *execs], merged)
    common.jacoco_report(args.baseline_exec, out / "baseline.xml", out / "baseline.csv")
    common.jacoco_report(merged, out / "merged.xml", out / "merged.csv")

    before, after = load_class_csv(out / "baseline.csv"), load_class_csv(out / "merged.csv")
    print("\nclass-level line deltas (target and related classes):")
    print(f"{'class':72} {'missed':>16} {'covered':>16}")
    for key in sorted(set(before) | set(after)):
        if not TARGET_RE.search(key):
            continue
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if bm != am or bc != ac:
            print(f"{key:72} {bm:>5}->{am:<9} {bc:>5}->{ac:<9}")

    if args.gaps_out:
        cmd = [sys.executable, str(TOOLKIT), "gaps", "--reach-tsv", str(args.reach_tsv),
               "--xml", str(out / "merged.xml"), "--out-dir", str(args.gaps_out)]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        if proc.returncode != 0:
            print(f"WARN: gaps recompute failed: {proc.stderr.strip()[:300]}", file=sys.stderr)
        gap_file = args.gaps_out / "missed-files.tsv"
        if gap_file.is_file():
            with gap_file.open() as fh:
                for row in csv.DictReader(fh, delimiter="\t"):
                    if row["sourcefile"] in {"CompilerAPI.java", "PersistenceStore.java"}:
                        print(f"gap {row['package']}.{row['sourcefile']}: "
                              f"missed_lines={row['missed_lines']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
