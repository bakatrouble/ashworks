#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Generate valid cli-config cases: the -compiler.* / top-level flag matrix.

Each case compiles the trivial Hello.as with a different set of valid
options (or a small valid source tweak), exercising the success paths of
CommandLineConfigurator, ToolsConfiguration, CompilerConfiguration and
friends. Only the standard library is used.

Usage: uv run --script valid.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import HELLO_AS, write_case  # noqa: E402



def emit(root: Path) -> int:
    n = 0

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as",
            bare: bool = False) -> None:
        nonlocal n
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main, bare)
        n += 1

    # Boolean toggles, both polarities where the default differs.
    add("v01-debug-false", ["-compiler.debug=false"], "debug off")
    add("v02-debug-true", ["-compiler.debug=true"], "debug on")
    add("v03-debug-bare", ["-compiler.debug"], "bare flag means true")
    add("v04-optimize-off", ["-compiler.optimize=false"], "no optimize")
    add("v05-omit-trace-off", ["-compiler.omit-trace-statements=false"],
        "keep trace statements")
    add("v06-strict-off", ["-strict=false"], "strict off")
    add("v07-warnings-off", ["-warnings=false"], "warnings master off")
    add("v08-verbose-stack", ["-compiler.verbose-stacktraces=true"])
    add("v09-accessible", ["-compiler.accessible=true"])
    add("v10-mobile", ["-compiler.mobile=true"],
        "mobile target flag")
    add("v11-adv-telemetry", ["-compiler.advanced-telemetry=true"])
    add("v12-context-root", ["-compiler.context-root=/app"])
    add("v13-network-off", ["-use-network=false"])
    add("v14-compress-off", ["-compiler.compress=false"])
    add("v15-show-as-warn", ["-compiler.show-actionscript-warnings=true"])
    add("v16-show-binding-off", ["-compiler.show-binding-warnings=false"])
    add("v17-show-deprecation-off",
        ["-compiler.show-deprecation-warnings=false"])
    add("v18-show-unused-off",
        ["-compiler.show-unused-type-selector-warnings=false"])
    add("v19-show-invalid-styles",
        ["-compiler.report-invalid-styles-as-warnings=true"])
    add("v20-show-shadowed-off",
        ["-compiler.show-shadowed-device-font-warnings=false"])
    add("v21-show-invalid-css-off",
        ["-compiler.show-invalid-css-property-warnings=false"])
    add("v22-allow-overlap", ["-compiler.allow-source-path-overlap=true"])
    add("v23-no-incremental-opt",
        ["-compiler.disable-incremental-optimizations=true"])
    add("v24-use-rb-meta", ["-compiler.use-resource-bundle-metadata=true"])
    add("v25-frame-loader", ["-generate-frame-loader=false"])
    add("v26-flash-type", ["-compiler.fonts.flash-type=true"])
    add("v27-adv-alias", ["-compiler.fonts.advanced-anti-aliasing=true"])
    add("v28-rt-design", ["-compiler.enable-runtime-design-layers=true"])
    add("v29-lazy-init", ["-lazy-init=false"])

    # Value options with valid values.
    add("v30-target-player", ["-target-player=11.1"], "explicit default")
    add("v31-swf-version", ["-swf-version=14"])
    add("v32-frame-rate", ["-default-frame-rate=30"])
    add("v33-bg-color", ["-default-background-color=0x000000"])
    add("v34-size", ["-default-size=800,600"])
    add("v35-script-limits", ["-default-script-limits=2000,120"])
    add("v36-locale", ["-locale=en_US"])
    add("v37-locale-multi", ["-locale=en_US,ja_JP"], "two locales")
    add("v38-encoding", ["-compiler.actionscript-file-encoding=UTF-8"])
    add("v39-min-version", ["-compiler.minimum-supported-version=3.0.0"])
    add("v40-mxml-compat", ["-compiler.mxml.compatibility-version=4.0.0"])
    add("v41-mxml-min", ["-compiler.mxml.minimum-supported-version=3.0.0"])
    add("v42-max-glyphs", ["-compiler.fonts.max-glyphs-per-face=500"])
    add("v43-max-cached-fonts", ["-compiler.fonts.max-cached-fonts=10"])
    add("v44-lang-range", ["-compiler.fonts.languages.language-range=en,US"])
    add("v45-preloader",
        ["-compiler.preloader=mx.preloaders.SparkDownloadProgressBar"])
    add("v46-metadata", ["-metadata.title=Hi", "-metadata.creator=Kurumi",
                         "-metadata.language=en", "-metadata.date=2026",
                         "-metadata.description=A test app",
                         "-metadata.publisher=Acme"])
    add("v47-localized-meta",
        ["-metadata.localized-title=Bonjour,fr_FR",
         "-metadata.localized-description=Une app,fr_FR"])
    add("v48-define-bool", ["-define=CONFIG::mode,true"],
        "config constant, boolean")
    add("v49-define-multi",
        ["-define=CONFIG::a,1", "-define=CONFIG::b,'x'",
         "-define=CONFIG::c,false"])
    add("v50-theme-empty", ["-compiler.theme="], "empty theme list")
    add("v51-source-append", ["-compiler.source-path+=."], "append op")
    add("v52-double-dash", ["--compiler.debug=true"], "double dash")
    add("v53-output-alias", ["-o=output.swf"], "short -o alias",
        None, "Hello.as", True)
    add("v53b-sp-alias", ["-sp=.", "-o=output.swf"], "source-path alias",
        None, "Hello.as", True)
    add("v53c-l-alias", ["-l+=" + "frameworks-libs", "-o=output.swf"],
        "library-path alias append", {"frameworks-libs/.keep": ""},
        "Hello.as", True)
    add("v53d-keep-alias", ["-keep=true", "-o=output.swf"], "keep alias",
        None, "Hello.as", True)
    add("v53e-rsl-alias", ["-rsl=http://example.com/lib.swf", "-o=output.swf"],
        "runtime-shared-libraries alias", None, "Hello.as", True)
    add("v54-rsl-static", ["-static-link-runtime-shared-libraries=true"])
    add("v55-externs", ["-externs=flash.display.Sprite"],
        "extern symbol that exists")
    add("v56-licenses", ["-licenses.license=prod,SN123"])
    add("v57-link-report-only",
        ["-link-report=my-report.xml", "-o=output.swf"],
        "link report under another name", None, "Hello.as", True)
    add("v58-keep-generated", ["-compiler.keep-generated-actionscript=true"],
        "generated AS kept on disk")
    add("v59-keep-signatures",
        ["-compiler.keep-generated-signatures=true",
         "-compiler.signature-directory=sigs"])
    add("v60-fonts-managers",
        ["-compiler.fonts.managers=flash.fonts.BatikFontManager"])
    add("v61-services-file",
        ["-compiler.services=svc-config.xml"],
        "real services config",
        {"svc-config.xml": (
            '<?xml version="1.0"?>\n<services-config>\n'
            '  <services/>\n</services-config>\n')})
    add("v62-namespace-manifest",
        ["-compiler.namespaces.namespace=http://example.com,ns-manifest.xml"],
        "custom namespace manifest",
        {"ns-manifest.xml": (
            '<?xml version="1.0"?>\n<componentPackage>\n</componentPackage>\n')})
    add("v63-lib-plus-framework",
        ["-compiler.library-path+=frameworks-libs"],
        "append to default lib path",
        {"frameworks-libs/.keep": ""})
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} valid cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
