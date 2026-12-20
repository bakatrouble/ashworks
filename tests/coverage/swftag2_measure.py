"""Coverage-only SWF decoder pass 2: reference JaCoCo exec + Rust port gaps.

Runs each case in tests/coverage/cases/swftag2/ through the Java reference
decoders under the JaCoCo agent and (optionally) through the Rust port with
identical inputs. No fingerprints, masks, divergence tables or corpus harness
files are read or written; cases are coverage inputs only.

The "before" baseline is a JaCoCo report rendered from --baseline-exec-dir
(default ~/tmp/reach, i.e. the reach snapshot's merged.exec). The "after"
report merges that baseline with this script's case execs, so the printed delta
is the contribution of this pass alone.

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
DEFAULT_CASES = ROOT / "tests/coverage/cases/swftag2"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach"
CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]
TARGET_RE = re.compile(
    r"(TagDecoder|TagEncoder|ActionEncoder|ActionDecoder|MovieMetaData|TagReader)"
)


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


def run(cmd: list[str], cwd: pathlib.Path, extra_env: dict[str, str]) -> tuple[int, str, str]:
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    env.update(extra_env)
    proc = subprocess.run(
        cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=300,
    )
    return proc.returncode, proc.stdout.decode(errors="replace"), proc.stderr.decode(errors="replace")


def jacoco_report(execs: list[pathlib.Path], out: pathlib.Path) -> None:
    cmd = [JAVA, "-jar", str(JACOCO / "lib/jacococli.jar"), "report",
           *(str(p) for p in execs)]
    for jar in CLASS_JARS:
        cmd += ["--classfiles", str(FLEX_HOME / "lib" / f"{jar}.jar")]
    sdk_src = ROOT / "apache-flex-sdk-4.16.1-src" / "modules"
    for module in SRC_ROOTS:
        cmd += ["--sourcefiles", str(sdk_src / module / "src/java")]
    cmd += ["--csv", str(out.with_suffix(".csv")), "--xml", str(out.with_suffix(".xml"))]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)


def load_targets(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out: dict[str, tuple[int, int]] = {}
    if not path.is_file():
        return out
    with path.open() as f:
        for row in csv.DictReader(f):
            if "CLASS" not in row or not TARGET_RE.search(row["CLASS"]):
                continue
            if "ActionEncoder$" in row["CLASS"] or "TagDecoder$" in row["CLASS"]:
                # keep only the outer classes in the printed delta
                continue
            key = f"{row['PACKAGE']}.{row['CLASS']}"
            out[key] = (int(row["LINE_MISSED"]), int(row["LINE_COVERED"]))
    return out


def reachable_delta(reach: pathlib.Path, before_xml: pathlib.Path,
                    after_xml: pathlib.Path) -> str:
    """Reachable in-scope covered-line delta, using the same rule as reach/metrics.py."""
    import xml.etree.ElementTree as ET
    import collections

    scope: dict[str, str] = {}
    with (ROOT / "tests/coverage/scope.csv").open() as f:
        for row in csv.DictReader(f):
            scope[row["package"]] = row["classification"]
    partial_allow = {
        "flex2.tools": {"Mxmlc", "CommandLineConfiguration", "ToolsConfiguration", "Tool",
                        "Target", "PreLink", "PostLink", "WebTierAPI", "VersionInfo",
                        "LicensesConfiguration"},
        "macromedia.asc.embedding": {"CompilerHandler", "ConfigVar", "ErrorConstants",
                                     "WarningConstants", "LintEvaluator"},
        "flash.fonts": {"FontManager", "CachedFontManager", "FontSet", "FSType"},
        "flash.swf.debug": {"DebugTable"},
        "flash.swf.tools": {"SizeReport"},
        "flex2.compiler.extensions": {"ExtensionManager", "IMxmlcExtension",
                                      "IPreCompileExtension"},
    }

    def in_scope(pkg: str, srcfile: str) -> bool:
        c = scope.get(pkg)
        if c == "in-scope":
            return True
        if c == "out-of-scope":
            return False
        if c == "partial":
            stem = srcfile[:-5] if srcfile.endswith(".java") else srcfile
            return stem in partial_allow.get(pkg, set())
        return False

    reach_lines = collections.defaultdict(set)
    with reach.open() as f:
        next(f)
        for line in f:
            parts = line.rstrip("\n").split("\t")
            owner, rflag, lines = parts[0], parts[3], (parts[5] if len(parts) > 5 else "")
            if rflag == "1" and lines:
                for n in lines.split(","):
                    if n:
                        reach_lines[owner].add(int(n))

    def covered(xml_path: pathlib.Path) -> tuple[int, int]:
        root = ET.parse(xml_path).getroot()
        owner_src: dict[str, tuple[str, str]] = {}
        for pkg in root.findall("package"):
            pname = pkg.get("name")
            for cls in pkg.findall("class"):
                owner_src[cls.get("name")] = (pname, cls.get("sourcefilename"))
        owned = collections.defaultdict(set)
        for owner, nums in reach_lines.items():
            key = owner_src.get(owner)
            if key and in_scope(key[0].replace("/", "."), key[1]):
                owned[key].update(nums)
        total = cov = 0
        for pkg in root.findall("package"):
            pname = pkg.get("name")
            for sf in pkg.findall("sourcefile"):
                key = (pname, sf.get("name"))
                if not in_scope(pname.replace("/", "."), key[1]):
                    continue
                interesting = owned.get(key, set())
                for ln in sf.findall("line"):
                    nr = int(ln.get("nr"))
                    if nr not in interesting:
                        continue
                    ci = int(ln.get("ci", "0"))
                    mi = int(ln.get("mi", "0"))
                    if ci + mi == 0:
                        continue
                    total += 1
                    if ci > 0:
                        cov += 1
        return cov, total

    bc, bt = covered(before_xml)
    ac, at = covered(after_xml)
    return (f"reachable in-scope covered {bc}/{bt} ({100.0*bc/bt:.2f}%) -> "
            f"{ac}/{at} ({100.0*ac/at:.2f}%), delta +{ac-bc}")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--port-bin", type=pathlib.Path)
    ap.add_argument("--port-swf-inspect", type=pathlib.Path)
    ap.add_argument("--javac", default="javac")
    ap.add_argument("--baseline-exec-dir", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--reach", type=pathlib.Path,
                    default=pathlib.Path.home() / "tmp/reach/reach.tsv")
    args = ap.parse_args()

    work = args.out / "work"
    exec_dir = args.out / "exec"
    for d in (work, exec_dir):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True, exist_ok=True)

    baseline_execs = sorted(args.baseline_exec_dir.glob("*.exec"))
    jacoco_report(baseline_execs, args.out / "baseline")
    before = load_targets(args.out / "baseline.csv")

    src_cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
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
            # swf-inspect dump takes exactly one file; probe cases carry many.
            files = []
            for name in meta["tool_args"]:
                prc, pso, pse = run([str(args.port_swf_inspect), "dump", name], case_work, {})
                _, pso_sha = normalize(pso, case_work)
                pse_raw, pse_sha = normalize(pse, case_work)
                files.append({"file": name, "exit": prc,
                              "stdout_sha256": pso_sha,
                              "stderr_sha256": pse_sha, "stderr": pse_raw})
            gap.update({
                "port_tool": "swf-inspect",
                "port_exit": max(f["exit"] for f in files),
                "port_files": files,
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

    execs = baseline_execs + sorted(exec_dir.glob("*.exec"))
    jacoco_report(execs, args.out / "report")
    after = load_targets(args.out / "report.csv")
    shutil.copy2(args.out / "report.csv", args.out / "after.csv")

    print(f"cases: {len(src_cases)} execs: {len(execs)}")
    print(f"{'class':70} {'missed':>14} {'covered':>14}")
    for key in sorted(set(before) | set(after)):
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if bm != am or bc != ac:
            print(f"{key:70} {bm:>5}->{am:<8} {bc:>5}->{ac:<8}")
    if args.reach.is_file():
        try:
            print(reachable_delta(args.reach, args.out / "baseline.xml", args.out / "report.xml"))
        except Exception as exc:  # pragma: no cover - diagnostic only
            print(f"reachable delta unavailable: {exc}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
