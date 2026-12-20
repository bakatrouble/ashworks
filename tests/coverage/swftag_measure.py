"""Coverage-only SWF tag/action case runner: reference JaCoCo exec + Rust port gaps.

Runs each case in tests/coverage/cases/swftag/ through the binary reference
compiler under the JaCoCo agent and (optionally) through a port ashworks-compat (mxmlc)
with identical arguments. No fingerprints, masks, divergence tables or
corpus harness files are read or written; cases are coverage inputs only.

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

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
WRAPPER = ROOT / "tests/coverage/mxmlc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/swftag"
CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]
TARGET_RE = re.compile(r"(TagDecoder|TagEncoder|ActionEncoder|ActionDecoder|MovieMetaData|TagReader)")


def normalize(text: str, work: pathlib.Path) -> tuple[str, str]:
    raw = text.replace("\r\n", "\n")
    raw = raw.replace(str(FLEX_HOME), "<FLEX_HOME>").replace(str(work), "<WORKDIR>")
    raw = raw.replace(str(ROOT), "<WORKSPACE>")
    raw = re.sub(r"mod=\"\d+\"", "mod=\"<MOD>\"", raw)
    raw = re.sub(r"\(\d+ bytes\)", "(SIZE bytes)", raw)
    lines = [ln.rstrip() for ln in raw.split("\n")]
    norm = "\n".join(lines)
    while norm.endswith("\n\n"):
        norm = norm[:-1]
    if norm and not norm.endswith("\n"):
        norm += "\n"
    return raw, hashlib.sha256(norm.encode()).hexdigest()


def run(cmd: list[str], cwd: pathlib.Path, extra_env: dict[str, str]) -> tuple[int, str, str]:
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    env.update(extra_env)
    proc = subprocess.run(
        cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=300,
    )
    return proc.returncode, proc.stdout.decode(errors="replace"), proc.stderr.decode(errors="replace")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--port-bin", type=pathlib.Path)
    ap.add_argument("--port-swf-inspect", type=pathlib.Path)
    ap.add_argument("--javac", default="javac")
    ap.add_argument("--baseline-csv", type=pathlib.Path,
                    default=ROOT / "tests/coverage/cases/swftag/baseline.jacoco.csv")
    ap.add_argument("--baseline-exec-dir", type=pathlib.Path,
                    help="JaCoCo exec dir from tests/coverage/measure.sh; merged with the RSL cases")
    args = ap.parse_args()

    work = args.out / "work"
    exec_dir = args.out / "exec"
    runs = args.out / "runs"
    for d in (work, exec_dir, runs):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True, exist_ok=True)

    src_cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    asset = args.cases_dir / "assets" / "minlib.swc"
    run_rows, gap_rows = [], []
    for case in src_cases:
        meta = json.loads((case / "case.json").read_text())
        case_work = work / meta["id"]
        case_work.mkdir()
        for entry in case.iterdir():
            if entry.name == "case.json":
                continue
            if entry.is_dir():
                shutil.copytree(entry, case_work / entry.name)
            elif entry.is_file():
                shutil.copy2(entry, case_work / entry.name)
        if asset.is_file():
            shutil.copy2(asset, case_work / asset.name)
        agent_env = {
            "JACOCO_AGENT": str(JACOCO / "lib/jacocoagent.jar"),
            "JAVA_COV": JAVA,
            "LC_ALL": "C",
        }
        tool = meta.get("tool")
        if tool == "javac-probe":
            helper = meta["helper"]
            run([args.javac, "--release", "8", "-nowarn",
                 "-cp", str(FLEX_HOME / "lib" / "*"), helper], case_work, {})
            argv = ["-javaagent:" + str(JACOCO / "lib/jacocoagent.jar")
                    + "=destfile=" + str(exec_dir / f"{meta['id']}.exec") + ",append=false",
                    "-cp", ".:" + str(FLEX_HOME / "lib" / "*"),
                    pathlib.Path(helper).stem, *meta["tool_args"]]
            rc, so, se = run([JAVA, *argv], case_work, {"LC_ALL": "C"})
        else:
            argv = [
                f"-link-report={case_work / 'link-report.xml'}",
                f"-output={case_work / 'output.swf'}",
                *meta["extra_args"], meta["main"],
            ]
            rc, so, se = run(
                [str(WRAPPER), str(exec_dir / f"{meta['id']}.exec"), *argv],
                case_work, agent_env,
            )
        _, so_sha = normalize(so, case_work)
        se_raw, se_sha = normalize(se, case_work)
        run_rows.append({
            "id": meta["id"], "exit": rc,
            "stdout_sha256": so_sha, "stderr_sha256": se_sha,
            "stderr": se_raw, "note": meta["note"], "args": meta.get("extra_args", []),
        })
        gap = {"id": meta["id"], "args": meta.get("extra_args", []), "reference_exit": rc,
               "reference_stderr_sha256": se_sha}
        if tool == "javac-probe" and args.port_swf_inspect:
            prc, pso, pse = run([str(args.port_swf_inspect), "dump", *meta["tool_args"]],
                                case_work, {})
            _, pso_sha = normalize(pso, case_work)
            pse_raw, pse_sha = normalize(pse, case_work)
            gap.update({
                "port_tool": "swf-inspect", "port_exit": prc,
                "port_stdout_sha256": pso_sha,
                "port_stderr_sha256": pse_sha, "port_stderr": pse_raw,
            })
        elif args.port_bin:
            prc, pso, pse = run([str(args.port_bin), *(["mxmlc"] if args.port_bin.stem == "ashworks-compat" else []), *argv], case_work, {"FLEX_HOME": str(FLEX_HOME)})
            _, pso_sha = normalize(pso, case_work)
            pse_raw, pse_sha = normalize(pse, case_work)
            gap.update({
                "port_exit": prc, "port_stdout_sha256": pso_sha,
                "port_stderr_sha256": pse_sha, "port_stderr": pse_raw,
            })
        gap_rows.append(gap)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in run_rows)
    )
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gap_rows)
    )

    execs = sorted(exec_dir.glob("*.exec"))
    if args.baseline_exec_dir:
        execs += sorted(args.baseline_exec_dir.glob("*.exec"))
    merged = args.out / "merged.exec"
    subprocess.run(
        [JAVA, "-jar", str(JACOCO / "lib/jacococli.jar"), "merge",
         *(str(p) for p in execs), "--destfile", str(merged)], check=True,
    )
    report = args.out / "report.csv"
    cmd = [JAVA, "-jar", str(JACOCO / "lib/jacococli.jar"), "report", str(merged)]
    for jar in CLASS_JARS:
        cmd += ["--classfiles", str(FLEX_HOME / "lib" / f"{jar}.jar")]
    sdk_src = ROOT / "apache-flex-sdk-4.16.1-src" / "modules"
    for module in SRC_ROOTS:
        cmd += ["--sourcefiles", str(sdk_src / module / "src/java")]
    cmd += ["--csv", str(report), "--xml", str(args.out / "report.xml")]
    subprocess.run(cmd, check=True)

    def load(path: pathlib.Path) -> dict[str, tuple[int, int]]:
        if not path.is_file():
            return {}
        out = {}
        for row in csv.DictReader(path.open()):
            if "CLASS" not in row or not TARGET_RE.search(row["CLASS"]):
                continue
            if True:
                key = f"{row['PACKAGE']}.{row['CLASS']}"
                out[key] = (int(row["LINE_MISSED"]), int(row["LINE_COVERED"]))
        return out

    before, after = load(args.baseline_csv), load(report)
    print(f"cases: {len(src_cases)} execs: {len(execs)}")
    print(f"{'class':70} {'missed':>14} {'covered':>14}")
    for key in sorted(set(before) | set(after)):
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if bm != am or bc != ac:
            print(f"{key:70} {bm:>5}->{am:<8} {bc:>5}->{ac:<8}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
