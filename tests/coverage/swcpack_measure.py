"""Coverage-only SWC/library packaging case runner: reference JaCoCo exec + Rust port gaps.

Stages each case in tests/coverage/cases/swcpack/, runs the reference Java
compc (SWC library compiler) or a javac probe over the SWC zip/SwfxParser API
under the JaCoCo agent, merges the case execs with the reachability baseline
exec, and reports class-level line deltas for the SWC packaging families.
Optionally records the Rust ashworks-compat (compc) / swf-inspect view of each case purely as
an observed port gap -- nothing in the Rust tree is read or changed.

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

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
WRAPPER = ROOT / "tests/coverage/compc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/swcpack"
DEFAULT_BASELINE_EXEC = pathlib.Path.home() / "tmp/reach/merged.exec"
SDK_SRC = ROOT / "apache-flex-sdk-4.16.1-src"
XSD_SRC = SDK_SRC / "modules/swfutils/src/java/flash/swf/tools/swfx.xsd"

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]
TARGET_RE = re.compile(
    r"(flex2\.compiler\.swc|flex2\.compiler\.CompilerSwcContext|"
    r"flex2\.compiler\.util\.Swc|flex2\.tools\.Swc|flash\.swf\.tools\.SwfxParser)"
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
    sdk_src = SDK_SRC / "modules"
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


def stage(case: pathlib.Path, work: pathlib.Path, assets: pathlib.Path, input_swc: pathlib.Path | None) -> None:
    work.mkdir(parents=True, exist_ok=True)
    for entry in case.iterdir():
        if entry.name == "case.json":
            continue
        if entry.is_dir():
            shutil.copytree(entry, work / entry.name, dirs_exist_ok=True)
        elif entry.is_file():
            shutil.copy2(entry, work / entry.name)
    manifest = case / "case.json"
    meta = json.loads(manifest.read_text()) if manifest.is_file() else {}
    for name in meta.get("assets", []):
        dest = work / name
        if name == "input.swc":
            if input_swc is not None:
                shutil.copy2(input_swc, dest)
            continue
        src = assets / name
        if not src.exists():
            continue
        if src.is_dir():
            shutil.copytree(src, dest, dirs_exist_ok=True)
        else:
            shutil.copy2(src, dest)
    # Stock SwfxParser looks up its schema as flash/swf/tools/swfx.xsd on the classpath.
    if XSD_SRC.is_file():
        xsd_dest = work / "flash/swf/tools/swfx.xsd"
        xsd_dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(XSD_SRC, xsd_dest)


def prepare_input_swc(assets: pathlib.Path, out: pathlib.Path, javac: str) -> pathlib.Path | None:
    """Build the shared already-compiled SWC input once, without coverage."""
    work = out / "prepare"
    stage(assets, work, assets, None)
    dest = out / "input.swc"
    env = {
        "JACOCO_AGENT": "", "JAVA_COV": JAVA, "LC_ALL": "C",
        "FLEX_HOME": str(FLEX_HOME),
        "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
    }
    rc, _, se = run(
        [str(WRAPPER), str(out / "prepare.exec"), "-source-path=.", "-output=input.swc",
         "-include-classes", "mylib.MyLibClass", "mylib.AnotherClass"],
        work, env,
    )
    if rc != 0 or not dest.is_file() and not (work / "input.swc").is_file():
        print(f"WARN: input.swc prepare rc={rc}: {se.strip()[-200:]}", flush=True)
        return None
    built = work / "input.swc"
    if built.is_file():
        shutil.copy2(built, dest)
    return dest if dest.is_file() else None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE_EXEC)
    ap.add_argument("--port-compc", type=pathlib.Path,
                    help="Rust ashworks-compat (compc) binary; observed port view only")
    ap.add_argument("--port-swf-inspect", type=pathlib.Path,
                    help="Rust swf-inspect binary (swc dump); observed port view only")
    ap.add_argument("--javac", default="javac")
    args = ap.parse_args()

    work_root, exec_root = args.out / "work", args.out / "exec"
    for d in (work_root, exec_root):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True, exist_ok=True)
    agent = JACOCO / "lib/jacocoagent.jar"
    lib_cp = str(FLEX_HOME / "lib" / "*")
    assets = args.cases_dir / "assets"
    input_swc = None
    if any((c / "case.json").is_file() and "input.swc" in (c / "case.json").read_text()
           for c in args.cases_dir.iterdir() if c.is_dir()):
        input_swc = prepare_input_swc(assets, args.out, args.javac)

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs: list[dict] = []
    gaps: list[dict] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool = meta["id"], meta["tool"]
        work = work_root / cid
        stage(case, work, assets, input_swc)
        env = {
            "JACOCO_AGENT": str(agent), "JAVA_COV": JAVA, "LC_ALL": "C",
            "FLEX_HOME": str(FLEX_HOME),
            "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
        }
        row: dict = {"id": cid, "tool": tool, "note": meta.get("note", "")}
        gap: dict = {"id": cid, "tool": tool, "port_available": False,
                     "port_note": "no Rust parity check unless --port-compc/--port-swf-inspect is given"}
        execs: list[pathlib.Path] = []
        outputs: list[str] = []

        def compc_step(argv: list[str], suffix: str, before_cmd: str | None = None):
            if before_cmd:
                subprocess.run(before_cmd, shell=True, cwd=work, check=True,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            dest = exec_root / f"{cid}{suffix}.exec"
            rc, so, se = run([str(WRAPPER), str(dest), *argv], work, env)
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
        elif tool == "compc-seq":
            steps = []
            for i, step in enumerate(meta["steps"]):
                r = compc_step(step["args"], f"-{i + 1}", step.get("before"))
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
            gaps.append(gap)
            continue

        gap.update({"reference_exit": row.get("exit"),
                    "reference_stdout_sha256": row.get("stdout_sha256"),
                    "reference_stderr_sha256": row.get("stderr_sha256")})

        if args.port_compc and tool in ("compc", "compc-seq"):
            port_work = work_root / f"{cid}-port"
            stage(case, port_work, assets, input_swc)
            pargs = meta["args"] if tool == "compc" else meta["steps"][-1]["args"]
            prc, pso, pse = run([str(args.port_compc), *(["compc"] if args.port_compc.stem == "ashworks-compat" else []), *pargs], port_work,
                                {"FLEX_HOME": str(FLEX_HOME), "LC_ALL": "C"})
            _, pso_sha = normalize(pso, port_work)
            pse_raw, pse_sha = normalize(pse, port_work)
            gap.update({"port_tool": "compc", "port_exit": prc,
                        "port_stdout_sha256": pso_sha, "port_stderr_sha256": pse_sha,
                        "port_stderr": pse_raw})
            if args.port_swf_inspect:
                for out_name in outputs:
                    swc = port_work / out_name
                    if swc.is_dir() or not swc.is_file():
                        continue
                    irc, iso, ise = run([str(args.port_swf_inspect), "swc", "dump", str(swc)],
                                        port_work, {})
                    _, iso_sha = normalize(iso, port_work)
                    ise_raw, ise_sha = normalize(ise, port_work)
                    gap.update({"port_inspect_exit": irc, "port_inspect_stdout_sha256": iso_sha,
                                "port_inspect_stderr_sha256": ise_sha,
                                "port_inspect_stderr": ise_raw})
        runs.append(row)
        gaps.append(gap)
        print(f"{cid:20} tool={tool:12} exit={row.get('exit')} execs={len(execs)}", flush=True)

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
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
