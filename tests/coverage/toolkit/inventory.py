"""Trigger inventory from bytecode constants and Java config-var declarations."""
from __future__ import annotations

import collections
import pathlib
import re

from . import common


def config_vars(repo_root: pathlib.Path = common.ROOT) -> set[str]:
    """Config variable names derived from cfgXxx setters (ConfigurationBuffer.c2h)."""
    found: set[str] = set()
    base = repo_root / "apache-flex-sdk-4.16.1-src/modules/compiler/src/java"
    pat = re.compile(r"\bcfg([A-Z][A-Za-z0-9_]*)\s*\(")
    for path in sorted(base.rglob("*.java")):
        if "/flex2/compiler/common/" not in path.as_posix() and \
           "/flex2/compiler/config/" not in path.as_posix() and \
           "/flex2/tools/" not in path.as_posix():
            continue
        text = path.read_text(errors="ignore")
        for match in pat.finditer(text):
            raw = match.group(1)
            name = re.sub(r"(?<!^)(?=[A-Z])", "-", raw).lower()
            if name:
                found.add(name)
    return found


def run_inventory(out_dir: pathlib.Path, repo_root: pathlib.Path = common.ROOT) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    classes = out_dir / "trigger-classes"
    classes.mkdir(exist_ok=True)
    java_src = pathlib.Path(__file__).with_name("Triggers.java")
    class_file = classes / "Triggers.class"
    if not class_file.exists() or class_file.stat().st_mtime < java_src.stat().st_mtime:
        rc, _out, err = common.run_cmd(
            [common.JAVAC_TOOL, "-d", str(classes), str(java_src)], timeout=120
        )
        if rc != 0:
            raise RuntimeError(f"javac Triggers.java failed: {err}")
    raw = out_dir / "triggers-raw.tsv"
    jars = [str(p) for p in common.jar_paths(include_deps=False)]
    rc, _stdout, err = common.run_cmd(
        [common.JAVA_TOOL, "-cp", str(classes), "Triggers", str(raw), *jars], timeout=300
    )
    if rc != 0:
        raise RuntimeError(f"trigger extractor failed: {err}")

    seen: set[tuple[str, str, str, str]] = set()
    rows: list[tuple[str, str, str, str]] = []
    with raw.open() as fh:
        next(fh)
        for line in fh:
            parts = line.rstrip("\n").split("\t")
            while len(parts) < 4:
                parts.append("")
            cls, kind, value, method = parts[:4]
            key = (cls, kind, value, method)
            if key not in seen:
                seen.add(key)
                rows.append(key)
    for name in sorted(config_vars(repo_root)):
        key = ("<flex-config>", "config_var", name, "")
        if key not in seen:
            seen.add(key)
            rows.append(key)
    rows.sort()

    out = out_dir / "trigger-inventory.tsv"
    with out.open("w") as fh:
        fh.write("class\tkind\tvalue\tmethod\n")
        for cls, kind, value, method in rows:
            fh.write(f"{cls}\t{kind}\t{value}\t{method}\n")

    counts = collections.Counter(kind for _cls, kind, _v, _m in rows)
    flags = sorted({v for cls, kind, v, _m in rows
                    if kind == "string" and re.fullmatch(r"-[a-z][a-z0-9.-]{2,}", v)})
    switches = collections.defaultdict(set)
    for cls, kind, value, _m in rows:
        if kind == "switch":
            switches[cls].add(int(value))
    lines = [
        "# Trigger inventory", "",
        f"Rows: {len(rows)}", "",
        "## Counts by kind", "",
    ]
    lines += [f"- `{kind}`: {count}" for kind, count in sorted(counts.items())]
    lines += ["", f"CLI-looking string literals: {len(flags)}", ""]
    lines += [f"- `{flag}`" for flag in flags[:120]]
    lines += ["", "## Classes with switch constants (top by distinct values)", ""]
    for cls, values in sorted(switches.items(), key=lambda kv: (-len(kv[1]), kv[0]))[:40]:
        sample = ", ".join(str(v) for v in sorted(values)[:20])
        lines.append(f"- `{cls}`: {len(values)} values ({sample})")
    lines += ["", f"Config variables: {len(config_vars(repo_root))}", ""]
    lines += [f"- `{v}`" for v in sorted(config_vars(repo_root))]
    (out_dir / "trigger-summary.md").write_text("\n".join(lines) + "\n")
    return {"rows": len(rows), "counts": dict(counts),
            "cli_literals": len(flags), "config_vars": len(config_vars(repo_root)),
            "inventory": str(out)}
