#!/usr/bin/env python3
"""Summarize a JaCoCo CSV + XML report into a small per-package baseline.

Reads the full per-class CSV (jacococli report --csv) and the XML report
(--xml, for per-method line counters), rolls classes up into the in-scope
package groups used by docs/workflow/coverage-baseline.md, and writes:

- baseline.csv: one row per package group plus TOTAL (small, checked in).
- tables printed on stdout as Markdown: per-package table, top 40
  least-covered classes by uncovered lines, top 20 biggest uncovered
  methods in in-scope packages (pasted into coverage-baseline.md).

Only the standard library is used.
"""
# /// script
# requires-python = ">=3.11"
# ///

import argparse
import csv
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

# (label, package prefixes). First match wins; order matters.
GROUPS = [
    ("flex2.compiler.mxml", ["flex2.compiler.mxml"]),
    ("flex2.compiler.as3", ["flex2.compiler.as3"]),
    ("flex2.compiler.css", ["flex2.compiler.css"]),
    ("flex2.compiler.media", ["flex2.compiler.media"]),
    ("flex2.compiler.swc", ["flex2.compiler.swc"]),
    ("flex2.compiler.io", ["flex2.compiler.io"]),
    ("flex2.compiler.config", ["flex2.compiler.config", "flex.messaging.config"]),
    ("flex2.compiler.i18n/util", ["flex2.compiler.i18n", "flex2.compiler.util",
                                  "flex2.compiler.common", "flash.localization"]),
    ("flex2.compiler (other)", ["flex2.compiler"]),
    ("flex2.linker", ["flex2.linker"]),
    ("flex2.tools", ["flex2.tools"]),
    ("macromedia.asc", ["macromedia.asc", "macromedia.abc"]),
    ("adobe.abc", ["adobe.abc"]),
    ("flash.swf", ["flash.swf"]),
    ("flash.css/svg/fonts", ["flash.css", "flash.svg", "flash.fonts",
                             "flash.graphics", "flash.util"]),
    ("com.adobe.fxg", ["com.adobe.fxg", "com.adobe.internal.fxg"]),
]


def group_of(package: str) -> str:
    for label, prefixes in GROUPS:
        if any(package == p or package.startswith(p + ".") for p in prefixes):
            return label
    return "other in-scope"


def pct(covered: int, missed: int) -> float:
    total = covered + missed
    return 100.0 * covered / total if total else 100.0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--csv", required=True, help="JaCoCo per-class CSV")
    ap.add_argument("--xml", required=True, help="JaCoCo XML report")
    ap.add_argument("--out", required=True, help="baseline.csv destination")
    args = ap.parse_args()

    classes = list(csv.DictReader(Path(args.csv).read_text().splitlines()))
    pkg_of_class = {}
    agg: dict[str, dict[str, int]] = {}
    for row in classes:
        pkg = row["PACKAGE"]
        pkg_of_class[row["CLASS"]] = pkg
        g = group_of(pkg)
        d = agg.setdefault(g, {"classes": 0, "ml": 0, "cl": 0, "mb": 0, "cb": 0})
        d["classes"] += 1
        d["ml"] += int(row["LINE_MISSED"])
        d["cl"] += int(row["LINE_COVERED"])
        d["mb"] += int(row["BRANCH_MISSED"])
        d["cb"] += int(row["BRANCH_COVERED"])

    methods: list[tuple[str, str, str, int, int]] = []
    root = ET.parse(args.xml).getroot()
    for pkg in root.iter("package"):
        for cls in pkg.iter("class"):
            for method in cls.iter("method"):
                line_missed = line_cov = 0
                for counter in method.iter("counter"):
                    if counter.get("type") == "LINE":
                        line_missed = int(counter.get("missed", 0))
                        line_cov = int(counter.get("covered", 0))
                if line_missed > 0:
                    methods.append((pkg.get("name", "").replace("/", "."),
                                    cls.get("name", "").replace("/", "."),
                                    f"{method.get('name', '')}{method.get('desc', '')}",
                                    line_missed, line_cov))
    methods.sort(key=lambda m: (-m[3], m[1], m[2]))
    in_scope_methods = [m for m in methods if group_of(m[0]) != "other in-scope"]

    order = [label for label, _ in GROUPS] + ["other in-scope"]
    with open(args.out, "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["package", "classes", "line_missed", "line_covered",
                    "line_cov_pct", "branch_missed", "branch_covered",
                    "branch_cov_pct"])
        totals = {"classes": 0, "ml": 0, "cl": 0, "mb": 0, "cb": 0}
        for label in order:
            d = agg.get(label)
            if not d:
                continue
            w.writerow([label, d["classes"], d["ml"], d["cl"],
                        f"{pct(d['cl'], d['ml']):.1f}",
                        d["mb"], d["cb"], f"{pct(d['cb'], d['mb']):.1f}"])
            for k, v in zip(("classes", "ml", "cl", "mb", "cb"), (d["classes"],
                             d["ml"], d["cl"], d["mb"], d["cb"])):
                totals[k] += v
        w.writerow(["TOTAL", totals["classes"], totals["ml"], totals["cl"],
                    f"{pct(totals['cl'], totals['ml']):.1f}",
                    totals["mb"], totals["cb"],
                    f"{pct(totals['cb'], totals['mb']):.1f}"])

    out = ["| package | classes | line cov % | branch cov % |",
           "|---|---|---|---|"]
    for label in order:
        d = agg.get(label)
        if d:
            out.append(f"| {label} | {d['classes']} | "
                       f"{pct(d['cl'], d['ml']):.1f} | "
                       f"{pct(d['cb'], d['mb']):.1f} |")
    out += ["", "| # | class | package | uncovered lines | line cov % |",
            "|---|---|---|---|---|"]
    ranked = sorted(classes, key=lambda r: (-int(r["LINE_MISSED"]), r["CLASS"]))
    ranked = [r for r in ranked if group_of(r["PACKAGE"]) != "other in-scope"]
    for i, r in enumerate(ranked[:40], 1):
        ml, cl = int(r["LINE_MISSED"]), int(r["LINE_COVERED"])
        out.append(f"| {i} | {r['CLASS']} | {r['PACKAGE']} | {ml} | "
                   f"{pct(cl, ml):.1f} |")
    out += ["", "| # | method | class | uncovered lines |",
            "|---|---|---|---|"]
    for i, (pkg, cls, meth, ml, _cl) in enumerate(in_scope_methods[:20], 1):
        out.append(f"| {i} | `{meth}` | {cls} | {ml} |")
    sys.stdout.write("\n".join(out) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
