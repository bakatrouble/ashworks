"""Coverage-only AST/ABC/SWF printer case runner.

Stages each case in tests/coverage/cases/astprint/, runs the reference tool
under the JaCoCo agent (asc parse-tree dump, macromedia.abc.Printer, mxmlc
data-binding, or swfdump listings), merges the case execs with a baseline
exec, and reports the class-level line/coverage delta for the printer
families. Optionally runs a port ashworks-compat (mxmlc) with identical arguments for the
mxmlc cases and records exit/stdout/stderr gaps.

No fingerprints, masks, divergence tables or corpus harness files are read
or written; cases are coverage inputs only.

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
import struct
import subprocess
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
WRAPPER = ROOT / "tests/coverage/mxmlc-jacoco.sh"
DEFAULT_CASES = ROOT / "tests/coverage/cases/astprint"
DEFAULT_BASELINE = pathlib.Path.home() / "tmp/reach/merged.exec"

CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
SRC_ROOTS = ["compiler", "swfutils", "fxgutils", "asc", "debugger"]
TARGET_RE = re.compile(
    r"(NodePrinter|macromedia\.abc\.Printer|PrettyPrinter|PrefixedPrettyPrinter|"
    r"EvaluationWatcher|SwfxPrinter|AbcPrinter|Disassembler|SyntaxTreeDumper)"
)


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


def doabc_blobs(data: bytes) -> list[bytes]:
    """Extract DoABC payloads (ABC bytes after the null-terminated name)."""
    if data[:3] == b"FWS":
        body = data[8:]
    elif data[:3] in (b"CWS", b"ZWS"):
        body = zlib.decompress(data[8:])
    else:
        return []
    nbits = body[0] >> 3
    p = 1 + ((4 * nbits + 7) // 8) + 4
    out: list[bytes] = []
    while p + 2 <= len(body):
        hdr = struct.unpack_from("<H", body, p)[0]
        p += 2
        code, length = hdr >> 6, hdr & 0x3F
        if length == 0x3F:
            length = struct.unpack_from("<I", body, p)[0]
            p += 4
        payload = body[p:p + length]
        p += length
        if code == 0:
            break
        if code == 82 and length >= 5:
            nul = payload.index(b"\0", 4)
            out.append(payload[nul + 1:])
    return out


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


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases-dir", type=pathlib.Path, default=DEFAULT_CASES)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--baseline-exec", type=pathlib.Path, default=DEFAULT_BASELINE)
    ap.add_argument("--port-bin", type=pathlib.Path)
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

    cases = sorted(p for p in args.cases_dir.iterdir() if (p / "case.json").is_file())
    runs: list[dict] = []
    gaps: list[dict] = []
    for case in cases:
        meta = json.loads((case / "case.json").read_text())
        cid, tool, main_src = meta["id"], meta["tool"], meta.get("main")
        argv_extra = list(meta.get("extra_args", []))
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
        prepare_out = work / "prepare.out"
        prepare_err = work / "prepare.err"
        row: dict = {"id": cid, "tool": tool, "args": argv_extra, "main": main_src,
                     "note": meta.get("note", "")}

        if tool in ("abcdump", "swfdump") and main_src:
            # Prepare a SWF with the reference compiler (no coverage agent),
            # then extract a DoABC body for macromedia.abc.Printer. Printer
            # flags are not mxmlc flags and are deliberately excluded here.
            prep_argv = [f"-link-report={work / 'prepare-link.xml'}",
                         f"-output={work / 'prepare.swf'}", main_src]
            prc, _, _ = run([str(WRAPPER), str(exec_root / f"{cid}.prepare.exec"),
                             *prep_argv], work, {"FLEX_HOME": str(FLEX_HOME),
                             "PLAYERGLOBAL_HOME": str(FLEX_HOME / "frameworks/libs/player"),
                             "LC_ALL": "C"})
            row["prepare_exit"] = prc
            (prepare_out).write_text("")
            (prepare_err).write_text("")
            swf = work / "prepare.swf"
            if tool == "abcdump":
                blobs = doabc_blobs(swf.read_bytes()) if swf.is_file() else []
                if not blobs:
                    row["error"] = "no DoABC tag in prepared SWF"
                    runs.append(row)
                    continue
                (work / "body-0.abc").write_bytes(blobs[0])
                row["abc_bytes"] = len(blobs[0])
                cmd = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                       "-cp", str(FLEX_HOME / "lib/asc.jar"), "macromedia.abc.Printer",
                       *argv_extra, "body-0.abc"]
            else:
                cmd = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                       "-jar", str(FLEX_HOME / "lib/swfdump.jar"), *argv_extra,
                       str(swf)]
        elif tool == "abcdump":
            cmd = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                   "-cp", str(FLEX_HOME / "lib/asc.jar"), "macromedia.abc.Printer"]
        elif tool == "asc":
            cmd = [JAVA, f"-javaagent:{agent}=destfile={exec_dest},append=false",
                   "-ea", f"-Dapplication.home={FLEX_HOME}", "-Xms32m", "-Xmx384m",
                   "-jar", str(FLEX_HOME / "lib/asc.jar"), *argv_extra, main_src]
        elif tool == "mxmlc":
            cmd = [str(WRAPPER), str(exec_dest),
                   f"-link-report={work / 'link-report.xml'}",
                   f"-output={work / 'output.swf'}", *argv_extra, main_src]
        else:
            row["error"] = f"unknown tool {tool}"
            runs.append(row)
            continue

        rc, so, se = run(cmd, work, env_cov)
        _, so_sha = normalize(so, work)
        se_raw, se_sha = normalize(se, work)
        row.update({"exit": rc, "stdout_sha256": so_sha,
                    "stderr_sha256": se_sha, "exec": exec_dest.is_file()})
        runs.append(row)

        gap: dict = {"id": cid, "tool": tool, "args": argv_extra,
                     "reference_exit": rc, "reference_stderr_sha256": se_sha}
        if args.port_bin and tool == "mxmlc":
            port_argv = [f"-link-report={work / 'link-report.xml'}",
                         f"-output={work / 'output.swf'}", *argv_extra, main_src]
            prc, pso, pse = run([str(args.port_bin), *(["mxmlc"] if args.port_bin.stem == "ashworks-compat" else []), *port_argv], work,
                                {"FLEX_HOME": str(FLEX_HOME)})
            _, pso_sha = normalize(pso, work)
            pse_raw, pse_sha = normalize(pse, work)
            gap.update({"port_exit": prc, "port_stdout_sha256": pso_sha,
                        "port_stderr_sha256": pse_sha, "port_stderr": pse_raw,
                        "port_gap": prc != rc or pso_sha != so_sha or pse_sha != se_sha})
        else:
            gap["port_available"] = False
            gap["port_note"] = "no Rust equivalent tool for this reference tool"
        gaps.append(gap)
        print(f"{cid:16} tool={tool:8} exit={rc} exec={exec_dest.is_file()}", flush=True)

    (args.out / "runs.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in runs))
    (args.out / "port_gaps.jsonl").write_text(
        "".join(json.dumps(r, sort_keys=True) + "\n" for r in gaps))

    execs = sorted(p for p in exec_root.glob("*.exec") if not p.name.endswith(".prepare.exec"))
    execs = [p for p in execs if p.is_file() and p.stat().st_size > 0]
    if not args.baseline_exec.is_file():
        raise SystemExit(f"baseline exec not found: {args.baseline_exec}")
    before_exec = args.out / "before.exec"
    shutil.copy2(args.baseline_exec, before_exec)
    report(before_exec, args.out / "before.csv", args.out / "before.xml")
    all_execs = [before_exec, *execs]
    merged = args.out / "merged.exec"
    jacoco(["merge", *(str(p) for p in all_execs), "--destfile", str(merged)])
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
            changed.append((key, bm, am, bc, ac))
            print(f"{key:60} {bm:5}->{am:<8} {bc:5}->{ac:<8}")
    (args.out / "delta.json").write_text(json.dumps(
        [{"class": k, "line_missed_before": bm, "line_missed_after": am,
          "line_covered_before": bc, "line_covered_after": ac}
         for k, bm, am, bc, ac in changed], indent=2) + "\n")
    print(f"changed target classes: {len(changed)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
