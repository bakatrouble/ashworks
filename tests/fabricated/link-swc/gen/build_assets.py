"""Build frozen SWC fixtures with the reference compc (one-time, then checked in)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import libspec  # noqa: E402
from common import ASSETS, FLEX_HOME, JAVA_COV  # noqa: E402

FLEX_JAR = os.path.join(FLEX_HOME, "lib", "compc.jar")


def run_compc(work: pathlib.Path, args: list[str]) -> tuple[int, str, str]:
    env = dict(os.environ, FLEX_HOME=FLEX_HOME,
               PLAYERGLOBAL_HOME=FLEX_HOME + "/frameworks/libs/player")
    env.pop("DISPLAY", None)
    cmd = [JAVA_COV, "-Xmx384m", "-Dsun.io.useCanonCaches=false",
           "-Djava.util.Arrays.useLegacyMergeSort=true",
           "-jar", FLEX_JAR, f"+flexlib={FLEX_HOME}/frameworks", *args]
    pr = subprocess.run(cmd, cwd=work, stdin=subprocess.DEVNULL,
                        capture_output=True, text=True, timeout=300, env=env)
    return pr.returncode, pr.stdout, pr.stderr


def build_all(scratch: pathlib.Path) -> dict:
    ASSETS.mkdir(parents=True, exist_ok=True)
    built: dict[str, str] = {}
    report: dict = {"flex_version": "Version 4.16.1 build 20171115", "libs": {}}
    for name in libspec.BUILD_ORDER:
        sources, argv_tmpl, note = libspec.LIBS[name]
        work = scratch / f"build-{name}"
        if work.exists():
            shutil.rmtree(work)
        work.mkdir(parents=True)
        argv: list[str] = []
        if name == "libDir":
            for rel, text in sources.items():
                p = work / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(text)
            argv = ["-directory=true", "-include-sources=com",
                    "-output=libDirOut"]
        else:
            for rel, text in sources.items():
                p = work / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(text)
            for a in argv_tmpl:
                if a.startswith("{PLUS}"):
                    dep = a[len("{PLUS}"):-len(".swc")]
                    argv.append(f"-compiler.external-library-path+={built[dep]}")
                else:
                    argv.append(a)
            argv.append(f"-output={name}.swc")
        rc, so, se = run_compc(work, ["-source-path=."] + argv)
        if rc != 0:
            raise SystemExit(f"compc {name} failed rc={rc}\n{so}\n{se}")
        if name == "libDir":
            dest = ASSETS / "libDir"
            if dest.exists():
                shutil.rmtree(dest)
            shutil.copytree(work / "libDirOut", dest)
            report["libs"][name] = {"argv": argv, "note": note,
                                    "entries": sorted(
                                        str(p.relative_to(dest))
                                        for p in dest.rglob("*") if p.is_file())}
        else:
            (ASSETS / f"{name}.swc").write_bytes((work / f"{name}.swc").read_bytes())
            srcdir = ASSETS / name
            if srcdir.exists():
                shutil.rmtree(srcdir)
            shutil.copytree(work, srcdir,
                            ignore=shutil.ignore_patterns("*.swc", "cache.dep"))
            for junk in ("cache.dep",):
                p = srcdir / junk
                if p.exists():
                    (p.unlink() if p.is_file() else shutil.rmtree(p))
            built[name] = str(ASSETS / f"{name}.swc")
            report["libs"][name] = {
                "argv": argv, "note": note,
                "bytes": (ASSETS / f"{name}.swc").stat().st_size}
    (ASSETS / "build.json").write_text(json.dumps(report, indent=1) + "\n")
    print(json.dumps(report, indent=1))
    return report


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="fab-ls-assets-") as tmp:
        build_all(pathlib.Path(tmp))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
