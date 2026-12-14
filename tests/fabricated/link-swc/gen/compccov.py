#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate compc-mode coverage candidates (FLEX-46, compc extension).

Deterministic, stdlib-only: each builder supplies case files, argv and
the reference SWC output name. The compc side of `flex2.tools`
(`Compc`, `CompcConfiguration`, `CompcPreLink`) is the coverage target;
fingerprints are recorded separately by `compile_all.one` with the
compc JaCoCo wrapper. No port behavior is changed by this generator.

Usage: uv run --script compccov.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import json
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from common import ASSETS, FLEX_HOME, JAVA_COV  # noqa: E402

FOO = """package com.acme {
public class Foo {
    public function Foo() {}
    public function hello():String { return "hi"; }
}
}
"""
BAR = """package com.acme {
public class Bar {
    public var foo:Foo;
    public function Bar() { foo = new Foo(); }
}
}
"""
BUNDLE = "greeting=hi\n"
CSS = """.button { color: #000000; }
"""
MANIFEST = """<?xml version="1.0"?>
<componentPackage>
  <component id="Foo" class="com.acme.Foo"/>
</componentPackage>
"""

# (id, files, argv, output) triples. `out` names the generated SWC.
CASES: list[tuple[str, dict, list[str], str]] = [
    ("cc-v-no-inputs", {}, ["-output=out.swc"], "out.swc"),
    ("cc-v-benchmark", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo", "-output=out.swc",
      "-benchmark=true"], "out.swc"),
    ("cc-v-inherit-only", {"com/acme/Foo.as": FOO, "com/acme/Bar.as": BAR},
     ["-source-path=.", "-include-classes=com.acme.Bar",
      "-include-inheritance-dependencies-only=true", "-output=out.swc"], "out.swc"),
    ("cc-v-missing-inherit-class", {},
     ["-include-inheritance-dependencies-only=true", "-output=out.swc"], "out.swc"),
    ("cc-v-dup-include-file", {"com/acme/Foo.as": FOO, "a.txt": "one\n", "b.txt": "two\n"},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-file=greeting,a.txt", "-include-file=greeting,b.txt",
      "-output=out.swc"], "out.swc"),
    ("cc-v-dup-stylesheet", {"com/acme/Foo.as": FOO, "a.css": CSS, "b.css": CSS},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-stylesheet=skin,a.css", "-include-stylesheet=skin,b.css",
      "-output=out.swc"], "out.swc"),
    ("cc-v-stylesheet-valid", {"com/acme/Foo.as": FOO, "skin.css": CSS},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-stylesheet=skin,skin.css", "-output=out.swc"], "out.swc"),
    ("cc-v-directory-nonempty", {"existing/file.txt": "x\n"},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-directory=true", "-output=existing"], "existing"),
    ("cc-v-directory-not-dir", {"out.swc": "not a directory\n"},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-directory=true", "-output=out.swc"], "out.swc"),
    ("cc-v-directory-empty", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-directory=true", "-output=exploded"], "exploded"),
    ("cc-v-root-obsolete", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo", "-root=.",
      "-output=out.swc"], "out.swc"),
    ("cc-v-compute-digest-off", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compute-digest=false", "-output=out.swc"], "out.swc"),
    ("cc-v-inherit-only-no-classes", {"a.txt": "one\n"},
     ["-include-inheritance-dependencies-only=true", "-include-file=greeting,a.txt",
      "-output=out.swc"], "out.swc"),
    ("cc-v-resource-bundle-root", {"com/acme/Foo.as": FOO,
                                   "bundles.properties": BUNDLE},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-resource-bundles=bundles", "-output=out.swc"], "out.swc"),
    ("cc-v-resource-bundle", {"com/acme/Foo.as": FOO,
                              "en_US/bundles.properties": BUNDLE},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-resource-bundles=bundles", "-output=out.swc"], "out.swc"),
    ("cc-v-min-supported", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-minimum-supported-version=3.0.0", "-output=out.swc"], "out.swc"),
    ("cc-v-version-filter", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compiler.enable-swc-version-filtering=true",
      "-minimum-supported-version=4.16.0", "-output=out.swc"], "out.swc"),
    ("cc-v-keep-generated", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compiler.keep-generated-actionscript=true",
      "-output=out.swc"], "out.swc"),
    ("cc-v-namespace-sources", {"com/acme/Foo.as": FOO, "ns-manifest.xml": MANIFEST},
     ["-source-path=.", "-compiler.namespaces.namespace+=http://acme.example.com/ns,ns-manifest.xml",
      "-include-namespaces+=http://acme.example.com/ns", "-output=out.swc"], "out.swc"),
    ("cc-v-lib-path", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compiler.library-path+=libA.swc", "-output=out.swc"], "out.swc"),
    ("cc-v-extern-path", {"com/beta/Baz.as": """package com.beta {
import com.acme.Foo;
public class Baz { public var foo:Foo; }
}
"""},
     ["-source-path=.", "-include-classes=com.beta.Baz",
      "-compiler.external-library-path+=libA.swc", "-output=out.swc"], "out.swc"),
    ("cc-v-includelibs", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compiler.include-libraries+=libA.swc", "-output=out.swc"], "out.swc"),
    ("cc-v-metadata", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-metadata.title=Demo", "-metadata.description=Demo lib",
      "-metadata.publisher=ACME", "-output=out.swc"], "out.swc"),
    ("cc-v-target-player", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-target-player=11.1", "-swf-version=14", "-output=out.swc"], "out.swc"),
    ("cc-v-accessible", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compiler.accessible=true", "-output=out.swc"], "out.swc"),
    ("cc-v-omit-trace", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-compiler.omit-trace-statements=false", "-output=out.swc"], "out.swc"),
    ("cc-i-bad-output-dir", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-output=/nonexistent/dir/out.swc"], "out.swc"),
    ("cc-i-bad-namespace", {},
     ["-compiler.namespaces.namespace=http://x.example.com/ns,nosuch.xml",
      "-include-namespaces+=http://x.example.com/ns", "-output=out.swc"], "out.swc"),
    ("cc-i-bad-bundle", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-resource-bundles=Nope", "-output=out.swc"], "out.swc"),
    # Round 3: ranked reachable SWC/linker methods (Swc.buildLibrary,
    # SwcAPI.exportSwc, CatalogWriter, SwcDynamicArchive, inheritance
    # dependencies, CompilerAPI.validateCompilationUnits).
    ("cc-v2-buildlib-multi", {"com/acme/Foo.as": FOO, "com/acme/Bar.as": BAR,
                              "data.txt": "payload\n"},
     ["-source-path=.", "-include-classes=com.acme.Foo,com.acme.Bar",
      "-include-file=payload,data.txt", "-compute-digest=true",
      "-output=out.swc"], "out.swc"),
    ("cc-v2-catalog-components", {"com/acme/Foo.as": FOO,
                                  "ns-manifest.xml": MANIFEST,
                                  "data.txt": "payload\n"},
     ["-source-path=.", "-compiler.namespaces.namespace+=http://acme.example.com/ns,ns-manifest.xml",
      "-include-namespaces+=http://acme.example.com/ns",
      "-include-file=payload,data.txt", "-compute-digest=true",
      "-output=out.swc"], "out.swc"),
    ("cc-v2-dynamic-archive", {"com/acme/Foo.as": FOO, "data.txt": "payload\n",
                               "skin.css": CSS, "bundles.properties": BUNDLE},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-file=payload,data.txt", "-include-stylesheet=skin,skin.css",
      "-include-resource-bundles=bundles", "-compute-digest=true",
      "-output=out.swc"], "out.swc"),
    ("cc-v2-directory-archive", {"com/acme/Foo.as": FOO, "data.txt": "payload\n"},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-include-file=payload,data.txt", "-directory=true",
      "-output=exploded"], "exploded"),
    ("cc-v2-inherit-deps", {"com/acme/Base.as": """package com.acme {
public class Base { public function Base() {} }
}
""",
                            "com/acme/Sub.as": """package com.acme {
public class Sub extends Base { public function Sub() { super(); } }
}
"""},
     ["-source-path=.", "-include-classes=com.acme.Sub",
      "-include-inheritance-dependencies-only=true", "-output=out.swc"], "out.swc"),
    ("cc-v2-type-error", {"com/acme/Bad.as": """package com.acme {
public class Bad { public function f():void { var x:int = "nope"; } }
}
"""},
     ["-source-path=.", "-include-classes=com.acme.Bad", "-output=out.swc"], "out.swc"),
    ("cc-v2-duplicate-def", {"com/acme/Foo.as": FOO, "other/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-source-path=other", "-output=out.swc"], "out.swc"),
    ("cc-v2-icons", {"com/ico/Iconed.as": """package com.ico {
[IconFile("icon.png")]
public class Iconed { public function Iconed() {} }
}
""", "icon.png": (ASSETS / "icon.png").read_bytes()},
     ["-source-path=.", "-include-classes=com.ico.Iconed",
      "-output=out.swc"], "out.swc"),
    ("cc-v2-rsl-link", {"com/acme/Foo.as": FOO},
     ["-source-path=.", "-include-classes=com.acme.Foo",
      "-runtime-shared-library-path=libA.swc,http://example.com/libA.swf",
      "-output=out.swc"], "out.swc"),
]

# Incremental: the real compc writes both the SWC and its .cache; freezing
# them as inputs exercises the up-to-date branch on the next (single) run.
INCREMENTAL_SEED = ("cc-v-incremental-seed", {"com/acme/Foo.as": FOO},
                    ["-source-path=.", "-include-classes=com.acme.Foo",
                     "-incremental=true", "-output=out.swc"], "out.swc")


def emit(out: pathlib.Path) -> int:
    liba = (ASSETS / "libA.swc").read_bytes()
    all_cases = CASES + [INCREMENTAL_SEED]
    manifest = []
    for cid, files, argv, outname in all_cases:
        d = out / cid
        d.mkdir(parents=True, exist_ok=True)
        for rel, value in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(value if isinstance(value, bytes) else value.encode())
        (d / "libA.swc").write_bytes(liba)
        manifest.append({"id": cid, "tool": "compc", "argv": argv,
                         "main": None, "opts": {"out": outname}})
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
    return len(manifest)


def make_incremental(stage: pathlib.Path, exec_root: pathlib.Path) -> None:
    """Freeze a real incremental seed into the staged case dir."""
    cid, files, argv, _ = INCREMENTAL_SEED
    work = stage / (cid + "-build")
    if work.exists():
        import shutil
        shutil.rmtree(work)
    work.mkdir(parents=True)
    for rel, value in files.items():
        p = work / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(value)
    (work / "libA.swc").write_bytes((ASSETS / "libA.swc").read_bytes())
    import os
    env = dict(os.environ, FLEX_HOME=FLEX_HOME,
               PLAYERGLOBAL_HOME=FLEX_HOME + "/frameworks/libs/player")
    env.pop("DISPLAY", None)
    subprocess.run( [JAVA_COV, "-jar", FLEX_HOME + "/lib/compc.jar",
                    f"+flexlib={FLEX_HOME}/frameworks", *argv],
                   cwd=work, env=env, stdin=subprocess.DEVNULL,
                   capture_output=True, timeout=300, check=False)
    seed = stage / cid
    for name in ("out.swc", "out.swc.cache"):
        if (work / name).is_file():
            (seed / name).write_bytes((work / name).read_bytes())
    print("incremental seed:", sorted(p.name for p in seed.iterdir()))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    stage = pathlib.Path(args.out)
    n = emit(stage)
    make_incremental(stage, stage / "exec")
    print(f"compccov: wrote {n} candidates to {stage}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
