"""Coverage-only SWF encoder pass 2: reference JaCoCo exec + Rust port gaps.

Stages each case in tests/coverage/cases/swfenc2/, runs the reference Java SWF
encoding path under the JaCoCo agent (a javac probe over TagEncoder, or the
stock flash.swf.tools.SwfxPrinter -encode tool), merges the case execs with the
before-exec (the reach baseline plus the first encoder script's cases), and
reports the class-level line deltas for the encoder families plus the toolkit
reachable in-scope delta.  Optionally records a Rust swf-inspect structural
dump for each input SWF; there is no Rust equivalent of the Java TagEncoder
API, so the gap is only noted, never fixed.

No fingerprints, masks, divergence tables or corpus harness files are read or
written; cases are coverage inputs only.

The before-exec is produced by regenerating the first encoder script:

    python3 tests/coverage/swfenc_measure.py --out ~/tmp/swfenc2cov-before

then passing ~/tmp/swfenc2cov-before/merged.exec as --baseline-exec here.

# /// script
# requires-python = ">=3.11"
# ///
"""
from __future__ import annotations

import argparse
import collections
import csv
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
DEFAULT_CASES = ROOT / "tests/coverage/cases/swfenc2"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/swfenc2cov-before/merged.exec"
DEFAULT_REACH = pathlib.Path.home() / "tmp/reach/reach.tsv"

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]
TARGET_RE = re.compile(r"(TagEncoder|ActionEncoder|TagEncoderReporter)")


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


def run(cmd: list[str], cwd: pathlib.Path, extra_env: dict[str, str], timeout: int = 300):
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    env.update(extra_env)
    proc = subprocess.run(
        cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout,
    )
    return proc.returncode, proc.stdout.decode(errors="replace"), proc.stderr.decode(errors="replace")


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


def load_classes(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    out: dict[str, tuple[int, int]] = {}
    if not path.is_file():
        return out
    for row in csv.DictReader(path.open()):
        if "CLASS" not in row:
            continue
        key = f"{row['PACKAGE']}.{row['CLASS']}"
        out[key] = (int(row["LINE_MISSED"]), int(row["LINE_COVERED"]))
    return out


def reachable_delta(reach: pathlib.Path, before_xml: pathlib.Path,
                    after_xml: pathlib.Path) -> str:
    """Reachable in-scope covered-line delta, using the same rule as reach/metrics.py."""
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
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--reach", type=pathlib.Path, default=DEFAULT_REACH)
    ap.add_argument("--port-swf-inspect", type=pathlib.Path)
    ap.add_argument("--javac", default="javac")
    args = ap.parse_args()

    work_root, exec_root = args.out / "work", args.out / "exec"
    for d in (work_root, exec_root):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    lib_cp = str(FLEX_HOME / "lib" / "*")

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs: list[dict] = []
    gaps: list[dict] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta["tool"]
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
        java_cov = [
            JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
            "-cp", f".:{lib_cp}",
        ]
        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": False,
                     "port_note": "no Rust equivalent of Java TagEncoder API"}
        swf_name = meta.get("swf") or (meta.get("tool_args") or [None])[0]

        if tool == "javac-probe":
            helper = meta["helper"]
            prc, pso, pse = run([args.javac, "--release", "8", "-nowarn",
                                 "-cp", lib_cp, helper], work, {})
            row["javac_exit"] = prc
            if prc != 0:
                row["error"] = pse.strip().splitlines()[-1] if pse.strip() else "javac failed"
                runs.append(row)
                gaps.append(gap)
                continue
            argv = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                    "-cp", f".:{lib_cp}", pathlib.Path(helper).stem, *meta.get("tool_args", [])]
            rc, so, se = run(argv, work, {"LC_ALL": "C"})
        elif tool == "swfx-encode":
            argv = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                    "-cp", lib_cp, "flash.swf.tools.SwfxPrinter",
                    *meta.get("extra_args", ["-encode"]), meta["swf"]]
            rc, so, se = run(argv, work, {"LC_ALL": "C"})
        else:
            row["error"] = f"unknown tool {tool}"
            runs.append(row)
            gaps.append(gap)
            continue

        _, so_sha = normalize(so, work)
        se_raw, se_sha = normalize(se, work)
        row.update({"exit": rc, "stdout_sha256": so_sha, "stderr_sha256": se_sha,
                    "exec": exec_dest.is_file()})
        gap.update({"reference_exit": rc, "reference_stdout_sha256": so_sha,
                    "reference_stderr_sha256": se_sha})
        if args.port_swf_inspect and swf_name and (work / swf_name).is_file():
            prc, pso, pse = run([str(args.port_swf_inspect), "dump", swf_name], work, {})
            _, pso_sha = normalize(pso, work)
            pse_raw, pse_sha = normalize(pse, work)
            gap.update({"port_tool": "swf-inspect", "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw,
                        "port_gap": "structural dump only; no encode API parity"})
        runs.append(row)
        gaps.append(gap)
        print(f"{cid:16} tool={tool:12} exit={rc} exec={exec_dest.is_file()}", flush=True)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gaps))

    execs = [p for p in exec_root.glob("*.exec") if p.is_file() and p.stat().st_size > 0]
    if not args.baseline_exec.is_file():
        raise SystemExit(f"baseline exec not found: {args.baseline_exec} (regenerate the first encoder script first)")
    before_exec = args.out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    report(before_exec, args.out / "before.csv", args.out / "before.xml")
    merged = args.out / "merged.exec"
    jacoco(["merge", *(str(p) for p in [before_exec, *execs]), "--destfile", str(merged)])
    report(merged, args.out / "report.csv", args.out / "report.xml")

    before, after = load_classes(args.out / "before.csv"), load_classes(args.out / "report.csv")
    print(f"\ncases: {len(cases)} execs: {len(execs)}")
    print(f"{'class':60} {'line missed':>14} {'line covered':>14}")
    changed = []
    for key in sorted(set(before) | set(after)):
        if not TARGET_RE.search(key):
            continue
        bm, bc = before.get(key, (0, 0))
        am, ac = after.get(key, (0, 0))
        if (bm, bc) != (am, ac):
            changed.append({"class": key, "line_missed_before": bm, "line_missed_after": am,
                            "line_covered_before": bc, "line_covered_after": ac})
            print(f"{key:60} {bm:5}->{am:<8} {bc:5}->{ac:<8}")
    (args.out / "delta.json").write_text(json.dumps(changed, indent=2) + "\n")
    print(f"changed target classes: {len(changed)}")

    if args.reach.is_file():
        try:
            print("\n" + reachable_delta(args.reach, args.out / "before.xml",
                                         args.out / "report.xml"))
        except Exception as exc:
            print(f"reachable delta unavailable: {exc}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
