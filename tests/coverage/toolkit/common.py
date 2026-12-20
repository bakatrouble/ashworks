"""Shared paths, JaCoCo helpers, scope filtering, and trigger-cost classification."""
from __future__ import annotations

import csv
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[3]
FLEX_HOME = pathlib.Path(
    os.environ.get("FLEX_HOME", os.path.expanduser("~/Applications/apache-flex-sdk-4.16.1-bin"))
)
JACOCO = pathlib.Path(
    os.environ.get("JACOCO_HOME", pathlib.Path.home() / "tmp/coverage/jacoco-0.8.16")
)
JAVA_COV = os.environ.get("JAVA_COV", "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
JAVA_TOOL = os.environ.get("JAVA_TOOL", "java")
JAVAC_TOOL = os.environ.get("JAVAC_TOOL", "javac")
WRAPPER = ROOT / "tests/coverage/mxmlc-jacoco.sh"
CLASS_JARS = [
    "mxmlc", "asc", "fxgutils", "swfutils", "flex-compiler-oem",
    "flex-messaging-common", "copylocale", "digest", "fcsh", "optimizer", "swcdepends",
]
PROJECT_JARS = CLASS_JARS[:11]
DEP_JARS = [
    "batik-all-flex.jar", "velocity-dep-1.4-flex.jar",
    "external/commons-collections.jar", "external/commons-discovery.jar",
    "external/commons-logging.jar", "external/xml-apis.jar",
    "external/xml-apis-ext.jar", "flex-tool-api.jar",
]
SRC_ROOTS = ["compiler", "asc", "fxgutils", "swfutils"]
PARTIAL_ALLOW = {
    "flex2.tools": {"Mxmlc", "CommandLineConfiguration", "ToolsConfiguration", "Tool",
                    "Target", "PreLink", "PostLink", "WebTierAPI", "VersionInfo",
                    "LicensesConfiguration"},
    "macromedia.asc.embedding": {"CompilerHandler", "ConfigVar", "ErrorConstants",
                                 "WarningConstants", "LintEvaluator"},
    "flash.fonts": {"FontManager", "CachedFontManager", "FontSet", "FSType"},
    "flash.swf.debug": {"DebugTable"},
    "flash.swf.tools": {"SizeReport"},
    "flex2.compiler.extensions": {"ExtensionManager", "IMxmlcExtension", "IPreCompileExtension"},
}


def load_scope(repo_root: pathlib.Path = ROOT) -> dict[str, str]:
    path = repo_root / "tests/coverage/scope.csv"
    with path.open() as fh:
        return {row["package"]: row["classification"] for row in csv.DictReader(fh)}


def in_scope(package_dot: str, sourcefile: str, scope: dict[str, str] | None = None) -> bool:
    scope = scope if scope is not None else load_scope()
    classification = scope.get(package_dot)
    if classification == "in-scope":
        return True
    if classification == "out-of-scope":
        return False
    if classification == "partial":
        stem = sourcefile[:-5] if sourcefile.endswith(".java") else sourcefile
        return stem in PARTIAL_ALLOW.get(package_dot, set())
    return False


def sdk_modules_source() -> pathlib.Path:
    return ROOT / "apache-flex-sdk-4.16.1-src/modules"


def jar_paths(include_deps: bool = True) -> list[pathlib.Path]:
    out = [FLEX_HOME / "lib" / f"{name}.jar" for name in PROJECT_JARS]
    if include_deps:
        out += [FLEX_HOME / "lib" / name for name in DEP_JARS]
    return out


def run_cmd(cmd: list[str], cwd: pathlib.Path | None = None,
            extra_env: dict[str, str] | None = None,
            timeout: int = 600) -> tuple[int, str, str]:
    env = dict(os.environ)
    env.pop("DISPLAY", None)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.run(
        cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout,
    )
    return proc.returncode, proc.stdout.decode(errors="replace"), proc.stderr.decode(errors="replace")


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


def stable_int(*parts: object) -> int:
    h = hashlib.sha256("\x1f".join(str(p) for p in parts).encode()).digest()
    return int.from_bytes(h[:8], "big")


def jacoco_merge(execs: list[pathlib.Path], dest: pathlib.Path) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    cmd = [JAVA_COV, "-jar", str(JACOCO / "lib/jacococli.jar"), "merge",
           *(str(p) for p in execs), "--destfile", str(dest)]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def jacoco_report(exec_path: pathlib.Path, xml_out: pathlib.Path,
                  csv_out: pathlib.Path | None = None) -> None:
    xml_out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [JAVA_COV, "-jar", str(JACOCO / "lib/jacococli.jar"), "report", str(exec_path)]
    for jar in CLASS_JARS:
        cmd += ["--classfiles", str(FLEX_HOME / "lib" / f"{jar}.jar")]
    for module in SRC_ROOTS:
        src = sdk_modules_source() / module / "src/java"
        if src.is_dir():
            cmd += ["--sourcefiles", str(src)]
    cmd += ["--xml", str(xml_out)]
    if csv_out:
        cmd += ["--csv", str(csv_out)]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def load_jacoco_xml(xml_path: pathlib.Path):
    """Return (class_to_source, source_lines, source_names).

    class_to_source maps internal class name -> (package_slash, sourcefile).
    source_lines maps (package_slash, sourcefile) -> {line: dict(covered, mb, cb)}.
    """
    root = ET.parse(xml_path).getroot()
    class_to_source: dict[str, tuple[str, str]] = {}
    source_lines: dict[tuple[str, str], dict[int, dict[str, int]]] = {}
    for pkg in root.findall("package"):
        pname = pkg.get("name", "")
        for cls in pkg.findall("class"):
            class_to_source[cls.get("name")] = (pname, cls.get("sourcefilename", ""))
        for sf in pkg.findall("sourcefile"):
            key = (pname, sf.get("name", ""))
            lines: dict[int, dict[str, int]] = {}
            for ln in sf.findall("line"):
                ci = int(ln.get("ci", "0"))
                mi = int(ln.get("mi", "0"))
                if ci + mi == 0:
                    continue
                lines[int(ln.get("nr"))] = {
                    "covered": 1 if ci > 0 else 0,
                    "mb": int(ln.get("mb", "0")),
                    "cb": int(ln.get("cb", "0")),
                }
            source_lines[key] = lines
    return class_to_source, source_lines


def load_reach(reach_tsv: pathlib.Path):
    """Parse reach.tsv into a list of method dicts."""
    out = []
    with reach_tsv.open() as fh:
        header = fh.readline().rstrip("\n").split("\t")
        idx = {name: i for i, name in enumerate(header)}
        for line in fh:
            parts = line.rstrip("\n").split("\t")
            while len(parts) < len(header):
                parts.append("")
            lines = [int(x) for x in parts[idx.get("lines", 5)].split(",") if x]
            out.append({
                "owner": parts[idx["owner"]],
                "name": parts[idx["name"]],
                "desc": parts[idx["desc"]],
                "reachable": parts[idx.get("reachable", 3)] == "1",
                "has_code": parts[idx.get("has_code", 4)] == "1",
                "lines": lines,
                "depth": int(parts[idx.get("depth", 6)] or -1),
            })
    return out


def trigger_class(owner: str, depth: int) -> tuple[str, int]:
    """Approximate trigger effort: class label and cost (1 easiest)."""
    low = owner.lower()
    if any(k in low for k in ("configuration", "configurator", "commandline", "configinfo")):
        label = "direct-config"
        base = 1
    elif any(k in low for k in ("parser", "scanner", "syntax", "builder", "mxml", "css")):
        label = "syntax-input"
        base = 2
    elif any(k in low for k in ("tag", "swf", "abc", "font", "fxg", "svg", "shape",
                                "movie", "action", "zip", "swc", "image", "media")):
        label = "asset"
        base = 3
    else:
        label = "multi-stage"
        base = 4
    return label, base + max(0, min(depth, 6))


def copy_case_inputs(src: pathlib.Path, dst: pathlib.Path) -> None:
    dst.mkdir(parents=True, exist_ok=True)
    for entry in src.iterdir():
        if entry.name in {"expect.json", "fingerprint.json", "case.json"}:
            continue
        if entry.is_dir():
            shutil.copytree(entry, dst / entry.name)
        elif entry.is_file():
            shutil.copy2(entry, dst / entry.name)
    shutil.copy2(src / "case.json", dst / "case.json")


def write_json(path: pathlib.Path, obj: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2, sort_keys=True) + "\n")
