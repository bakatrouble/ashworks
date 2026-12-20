#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Greedy JaCoCo selection for fabricated cli-config cases.

For each candidate case (sorted by id): compile under the JaCoCo agent,
render a per-case XML report, and keep the case iff it covers
cli-config-package lines/branches that neither the baseline nor any
earlier-kept case covered. Writes cases.tsv (id, command, expect file,
new lines, new branches) and expect.json fingerprints for kept cases only.

In-scope packages: flex2.compiler.config, flex2.compiler.common, and the
Mxmlc-path classes of flex2.tools (Mxmlc, CommandLineConfiguration,
ToolsConfiguration, Tool, Target, PreLink, PostLink, WebTierAPI,
VersionInfo, LicensesConfiguration, including their inner classes).
flex.messaging.config and the sibling-tool classes (compc/asdoc/oem/...)
are out of scope and never counted.

Usage: uv run --script greedy.py --cases <dir> --out <dir> --baseline-xml <xml>
Env: FLEX_HOME, JACOCO_HOME, JAVA_COV. Only the standard library is used.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import compile_case, default_command  # noqa: E402

TOOLS_INSCOPE_FILES = {
    # Top-level Mxmlc-path classes of flex2.tools (source file stems).
    "Mxmlc", "CommandLineConfiguration", "ToolsConfiguration", "Tool",
    "Target", "PreLink", "PostLink", "WebTierAPI", "VersionInfo",
    "LicensesConfiguration",
}


def in_scope(pkg: str, srcfile: str) -> bool:
    if pkg in ("flex2.compiler.config", "flex2.compiler.common"):
        return True
    if pkg == "flex2.tools":
        stem = srcfile[:-5] if srcfile.endswith(".java") else srcfile
        return stem in TOOLS_INSCOPE_FILES
    return False


def covered_items(xml_path: Path) -> set[tuple[str, str, int, str]]:
    """Covered (package, file, line, kind) items; kind is line|branch.

    (JaCoCo XML nests <line> under <sourcefile>, not <class>; inner
    classes share their top-level file's lines, which is exactly the
    granularity the per-class CSV line counters use.)
    """
    items: set[tuple[str, str, int, str]] = set()
    root = ET.parse(xml_path).getroot()
    for pkg in root.iter("package"):
        pname = pkg.get("name", "").replace("/", ".")
        for sf in pkg.iter("sourcefile"):
            fname = sf.get("name", "")
            if not in_scope(pname, fname):
                continue
            for line in sf.iter("line"):
                nr = int(line.get("nr", "0"))
                if int(line.get("ci", "0")) > 0:
                    items.add((pname, fname, nr, "line"))
                if int(line.get("cb", "0")) > 0:
                    items.add((pname, fname, nr, "branch"))
    return items


def report_xml(exec_path: Path, out_xml: Path, flex_home: str, sdk_src: str,
               java_cov: str, cli: str) -> None:
    cmd = [java_cov, "-jar", cli, "report", str(exec_path),
           "--classfiles", flex_home + "/lib/mxmlc.jar",
           "--sourcefiles", sdk_src + "/modules/compiler/src/java",
           "--xml", str(out_xml)]
    subprocess.run(cmd, capture_output=True, check=True, timeout=300)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cases", required=True)
    ap.add_argument("--out", required=True, help="kept-cases root")
    ap.add_argument("--baseline-xml", required=True)
    ap.add_argument("--work", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "cli-select"))
    ap.add_argument("--flex-home",
                    default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    ap.add_argument("--sdk-src",
                    default=str(Path(__file__).resolve().parents[4] / "apache-flex-sdk-4.16.1-src"))
    args = ap.parse_args()

    flex_home = os.environ.get("FLEX_HOME", args.flex_home)
    jacoco_home = os.environ.get(
        "JACOCO_HOME", os.path.expanduser("~/tmp/coverage/jacoco-0.8.16"))
    java_cov = os.environ.get(
        "JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
    agent = jacoco_home + "/lib/jacocoagent.jar"
    cli = jacoco_home + "/lib/jacococli.jar"
    os.environ["JACOCO_AGENT"] = agent
    os.environ["JAVA_COV"] = java_cov

    known = covered_items(Path(args.baseline_xml))
    print(f"baseline cli-config covered items: {len(known)}")
    cases_dir = Path(args.cases)
    out_dir = Path(args.out)
    work_root = Path(args.work)
    wrap = Path(__file__).resolve().parents[4] / "tests/coverage/mxmlc-jacoco.sh"

    ids = sorted(p.name for p in cases_dir.iterdir() if p.is_dir())
    kept: list[tuple[str, int, int]] = []  # (id, new_lines, new_branches)
    # Fixed-length workdir names: -compiler.debug outputs embed the absolute
    # source path, so a varying workdir length would wobble fingerprints.
    for idx, cid in enumerate(ids):
        src = cases_dir / cid
        meta = json.loads((src / "case.json").read_text(encoding="utf-8"))
        work = work_root / f"c{idx:04d}"
        if work.exists():
            shutil.rmtree(work)
        work.mkdir(parents=True, exist_ok=True)
        for item in src.iterdir():
            if item.name in ("expect.json", "case.json"):
                continue
            dst = work / item.name
            if item.is_dir() and not item.is_symlink():
                shutil.copytree(item, dst)
            elif not item.is_dir():
                shutil.copy2(item, dst)
        dest = work / "cov.exec"
        if dest.exists():
            dest.unlink()
        env = dict(os.environ)
        env["FLEX_HOME"] = flex_home
        env["PLAYERGLOBAL_HOME"] = flex_home + "/frameworks/libs/player"
        env.pop("DISPLAY", None)
        cmd = ["bash", str(wrap), str(dest)]
        if not meta.get("bare"):
            cmd += ["-link-report=link-report.xml", "-output=output.swf"]
        cmd += list(meta.get("extra_args", []))
        if meta.get("main"):
            cmd.append(meta["main"])
        try:
            proc = subprocess.run(cmd, cwd=work, env=env,
                                  stdin=subprocess.DEVNULL,
                                  capture_output=True, timeout=600)
            rc = proc.returncode
        except subprocess.TimeoutExpired:
            rc = 124
        if not dest.exists():
            print(f"{cid}: NO EXEC (exit {rc}), skipped")
            continue
        xml_path = work / "cov.xml"
        try:
            report_xml(dest, xml_path, flex_home, args.sdk_src,
                       java_cov, cli)
        except subprocess.CalledProcessError as exc:
            print(f"{cid}: report failed: {exc}, skipped")
            continue
        items = covered_items(xml_path)
        new = items - known
        new_lines = sum(1 for i in new if i[3] == "line")
        new_branches = sum(1 for i in new if i[3] == "branch")
        if not new:
            print(f"{cid}: +0 (exit {rc}), dropped")
            continue
        known |= new
        kept.append((cid, new_lines, new_branches))
        print(f"{cid}: +{new_lines} lines +{new_branches} branches "
              f"(exit {rc}), KEPT")
        kdir = out_dir / cid
        if kdir.exists():
            shutil.rmtree(kdir)
        kdir.mkdir(parents=True, exist_ok=True)
        for item in src.iterdir():
            if item.name in ("expect.json",):
                continue
            dst = kdir / item.name
            if item.is_dir() and not item.is_symlink():
                shutil.copytree(item, dst)
            elif not item.is_dir():
                shutil.copy2(item, dst)
        fpw = work_root / f"p{idx:04d}"
        if fpw.exists():
            shutil.rmtree(fpw)
        fp = compile_case(kdir, fpw, flex_home)
        fp["command"] = default_command(meta)
        (kdir / "expect.json").write_text(
            json.dumps(fp, indent=1) + "\n", encoding="utf-8")

    out_dir.mkdir(parents=True, exist_ok=True)
    rows = ["id\tcommand\texpect\tnew_lines\tnew_branches"]
    for cid, nl, nb in kept:
        meta = json.loads((out_dir / cid / "case.json").read_text(
            encoding="utf-8"))
        cmd = " ".join(default_command(meta))
        rows.append(f"{cid}\t{cmd}\t{cid}/expect.json\t{nl}\t{nb}")
    (out_dir / "cases.tsv").write_text("\n".join(rows) + "\n",
                                       encoding="utf-8")
    h = hashlib.sha256("\n".join(r[0] for r in kept).encode()).hexdigest()[:12]
    print(f"kept {len(kept)}/{len(ids)} cases, order-hash {h}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
