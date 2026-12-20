#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Greedy JaCoCo selection for the fabricated mutation corpus.

For each staged candidate (sorted by id): compile under the JaCoCo agent,
render a per-case XML report, and keep the case iff it covers in-scope
lines/branches that neither the baseline nor any earlier-kept case covered,
and its normalized diagnostic text is new (one kept input per distinct
diagnostic). Writes kept cases to tests/fabricated/mutation/cases/<id>/
(sources + fingerprint.json) and a cases.tsv index.

In-scope (mutation area): the ASC lexer/parser recovery path
(macromedia.asc.parser all; macromedia.asc.util Context/ContextStatics;
macromedia.asc.embedding LintEvaluator), the MXML parser recovery path
(flex2.compiler.mxml all, incl. the JavaCC Parser/TokenMgrError), and the
diagnostics-formatting path (flex2.compiler.as3 CodeFragmentLogAdapter;
flex2.compiler.util loggers/messages/ThreadLocalToolkit).

Usage: uv run --script greedy.py [--stage DIR] [--cases DIR] [--rebless ID...]
Env: FLEX_HOME, FLEX_SDK_SRC, JACOCO_HOME, JAVA_COV. Stdlib only.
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
from common import diag_sig, run_compile, sibling_stderrs  # noqa: E402

ROOT = Path(__file__).resolve().parents[4]
BASELINE_XML = Path(os.environ.get("TMPDIR", "/tmp")) / "cov" / "jacoco.xml"

MXML_FILES = {"Parser.java", "TokenMgrError.java", "ParseException.java",
              "Token.java", "MxmlLogAdapter.java", "SourceCodeBuffer.java",
              "MxmlCompiler.java", "InterfaceCompiler.java",
              "ImplementationCompiler.java", "ImplementationGenerator.java",
              "Element.java", "Attribute.java", "AbstractSyntaxTreeLogAdapter.java",
              "MXMLNamespaces.java", "MxmlConfiguration.java"}
UTIL_FILES = {"AbstractLogger.java", "ConsoleLogger.java", "CompilerMessage.java",
              "LocalLogger.java", "AbstractLogAdapter.java",
              "ThreadLocalToolkit.java", "CompilerControl.java"}


def in_scope(pkg: str, srcfile: str) -> bool:
    if pkg == "macromedia.asc.parser":
        return True
    if pkg == "macromedia.asc.util":
        return srcfile in ("Context.java", "ContextStatics.java")
    if pkg == "macromedia.asc.embedding":
        return srcfile == "LintEvaluator.java"
    if pkg == "flex2.compiler.mxml":
        return True
    if pkg == "flex2.compiler.as3":
        return srcfile in ("CodeFragmentLogAdapter.java", "MetaDataParser.java",
                           "As3Compiler.java")
    if pkg == "flex2.compiler.util":
        return srcfile in UTIL_FILES
    return False


def covered_items(xml_path: Path) -> set[tuple[str, str, int, str]]:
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
           "--classfiles", flex_home + "/lib/asc.jar",
           "--sourcefiles", sdk_src + "/modules/compiler/src/java",
           "--sourcefiles", sdk_src + "/modules/asc/src/java",
           "--xml", str(out_xml)]
    subprocess.run(cmd, capture_output=True, check=True, timeout=300)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stage", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "mut-stage"))
    ap.add_argument("--cases", default=str(ROOT / "tests/fabricated/mutation/cases"))
    ap.add_argument("--work", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "mut-work"))
    ap.add_argument("--flex-home", default=os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
    ap.add_argument("--sdk-src", default=str(ROOT / "apache-flex-sdk-4.16.1-src"))
    ap.add_argument("--baseline-xml", default=str(BASELINE_XML))
    args = ap.parse_args()

    flex_home = os.environ.get("FLEX_HOME", args.flex_home)
    jacoco_home = os.environ.get("JACOCO_HOME",
                                 os.path.expanduser("~/tmp/coverage/jacoco-0.8.16"))
    java_cov = os.environ.get("JAVA_COV",
                              "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
    cli = jacoco_home + "/lib/jacococli.jar"

    known = covered_items(Path(args.baseline_xml))
    print(f"baseline mutation-area covered items: {len(known)}")
    sib = sibling_stderrs()
    print(f"sibling kept stderr texts: {len(sib)}")
    seen_sig: set[str] = set()

    stage = Path(args.stage)
    cases = Path(args.cases)
    work_root = Path(args.work)
    exec_root = work_root / "exec"
    xml_root = work_root / "xml"
    for d in (exec_root, xml_root):
        d.mkdir(parents=True, exist_ok=True)
    ids = sorted(p.name for p in stage.iterdir() if p.is_dir())
    kept: list[tuple[str, str, int, int, str]] = []
    dropped = 0
    for cid in ids:
        cdir = stage / cid
        meta = json.loads((cdir / "case.json").read_text(encoding="utf-8"))
        work = work_root / "w"
        if work.exists():
            shutil.rmtree(work)
        work.mkdir(parents=True, exist_ok=True)
        for src in cdir.iterdir():
            if src.name == "case.json":
                continue
            shutil.copy2(src, work / src.name)
        dest = exec_root / f"{cid}.exec"
        if dest.exists():
            dest.unlink()
        fp = run_compile(work, meta, flex_home, 180, str(dest))
        if fp["exit"] == 124 or "StackOverflowError" in fp["stderr"] \
                or "OutOfMemoryError" in fp["stderr"] \
                or "<TIMEOUT>" in fp["stderr"]:
            print(f"drop {cid}: unstable (exit={fp['exit']})")
            dropped += 1
            continue
        if not dest.exists():
            print(f"drop {cid}: no exec data")
            dropped += 1
            continue
        xml_path = xml_root / f"{cid}.xml"
        try:
            report_xml(dest, xml_path, flex_home, args.sdk_src, java_cov, cli)
            items = covered_items(xml_path)
        except subprocess.CalledProcessError as exc:
            print(f"drop {cid}: report failed: {exc}")
            dropped += 1
            continue
        finally:
            if xml_path.exists():
                xml_path.unlink()
        new = items - known
        new_lines = sum(1 for i in new if i[3] == "line")
        new_branches = sum(1 for i in new if i[3] == "branch")
        sig = hashlib.sha256(diag_sig(fp["stderr"], fp["exit"]).encode()).hexdigest()
        if fp["stderr"]:
            if fp["stderr"] in sib:
                print(f"drop {cid}: diagnostic already kept by sibling agent")
                dropped += 1
                continue
            if sig in seen_sig:
                print(f"drop {cid}: duplicate diagnostic "
                      f"(new={new_lines}l/{new_branches}b)")
                dropped += 1
                continue
            seen_sig.add(sig)
        # Empty stderr (clean compile): no diagnostic text exists, so the
        # only dedupe key is the newly covered line group (greedy below).
        if not new:
            print(f"drop {cid}: no new coverage")
            dropped += 1
            continue
        known |= new
        out = cases / cid
        if out.exists():
            shutil.rmtree(out)
        out.mkdir(parents=True, exist_ok=True)
        for src in cdir.iterdir():
            if src.name == "case.json":
                continue
            shutil.copy2(src, out / src.name)
        (out / "case.json").write_text(json.dumps(meta, indent=1) + "\n")
        cmd = ["mxmlc"] + list(meta.get("extra_args", [])) + [meta["main"]]
        fingerprint = {
            "id": cid, "command": cmd, "exit": fp["exit"],
            "stdout_norm": fp["stdout"], "stderr_norm": fp["stderr"],
            "stdout_norm_sha256": hashlib.sha256(fp["stdout"].encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(fp["stderr"].encode()).hexdigest(),
            "swf_tags": fp["swf_tags"], "swf_abc_sha256": fp["swf_abc_sha256"],
            "link_report_sha256": fp["link_report_sha256"],
            "coverage_new_lines": new_lines, "coverage_new_branches": new_branches,
            "aim": meta.get("aim", ""), "seed": meta.get("seed", ""),
        }
        (out / "fingerprint.json").write_text(json.dumps(fingerprint, indent=1) + "\n",
                                                 encoding="utf-8")
        cmd_str = " ".join(cmd)
        kept.append((cid, cmd_str, new_lines, new_branches, meta.get("aim", "")))
        print(f"KEEP {cid}: +{new_lines}l/+{new_branches}b exit={fp['exit']} :: "
              f"{meta.get('aim', '')[:60]}")

    with open(cases.parent / "cases.tsv", "w", encoding="utf-8") as fh:
        fh.write("id\tcommand\tfingerprint\tcover_lines\tcover_branches\n")
        for cid, cmd_str, nl, nb, _ in kept:
            fh.write(f"{cid}\t{cmd_str}\tcases/{cid}/fingerprint.json\t{nl}\t{nb}\n")
    total_l = sum(nl for _, _, nl, _, _ in kept)
    total_b = sum(nb for _, _, _, nb, _ in kept)
    print(f"kept {len(kept)} cases, +{total_l} lines/+{total_b} branches, "
          f"dropped {dropped}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())