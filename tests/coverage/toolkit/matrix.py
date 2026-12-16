"""Pairwise option-matrix candidate generator for guided coverage runs."""
from __future__ import annotations

import itertools
import json
import pathlib
import shutil

from . import common


def gather_options(source_dirs: list[pathlib.Path]) -> list[str]:
    """Self-contained CLI/config option strings found in existing case.json files."""
    opts: set[str] = set()
    for root in source_dirs:
        if not root.is_dir():
            continue
        for cj in sorted(root.rglob("case.json")):
            try:
                meta = json.loads(cj.read_text())
            except json.JSONDecodeError:
                continue
            for arg in meta.get("extra_args", []):
                if not isinstance(arg, str) or not arg.startswith("-"):
                    continue
                if any(ch in arg for ch in "/\\") or arg.endswith((".xml", ".swc", ".as", ".mxml", ".css", ".swf")):
                    continue
                if len(arg) > 120:
                    continue
                opts.add(arg)
    return sorted(opts)


def generate_matrix(base_dir: pathlib.Path, out_dir: pathlib.Path,
                    options: list[str], max_options: int = 24) -> dict:
    opts = sorted(dict.fromkeys(options))[:max_options]
    meta = json.loads((base_dir / "case.json").read_text())
    cases_out = out_dir / "cases"
    if cases_out.exists():
        shutil.rmtree(cases_out)
    cases_out.mkdir(parents=True)
    combos: list[tuple[str, ...]] = [(o,) for o in opts]
    combos += list(itertools.combinations(opts, 2))
    rows = []
    for idx, combo in enumerate(combos):
        digest = f"{common.stable_int(*combo):016x}"[:10]
        cid = f"matrix-{idx:04d}-{digest}"
        dest = cases_out / cid
        dest.mkdir()
        for entry in sorted(base_dir.iterdir()):
            if entry.name in {"case.json", "expect.json", "fingerprint.json"}:
                continue
            if entry.is_dir():
                shutil.copytree(entry, dest / entry.name)
            elif entry.is_file():
                shutil.copy2(entry, dest / entry.name)
        m2 = dict(meta)
        m2["id"] = cid
        m2["extra_args"] = list(meta.get("extra_args", [])) + list(combo)
        m2["note"] = f"pairwise option matrix: {' '.join(combo)}"
        (dest / "case.json").write_text(json.dumps(m2, indent=2) + "\n")
        rows.append((cid, " ".join(combo)))
    manifest = out_dir / "matrix.tsv"
    manifest.write_text("id\toptions\n" + "".join(f"{cid}\t{opt}\n" for cid, opt in rows))
    return {"options": len(opts), "candidates": len(rows),
            "cases_dir": str(cases_out), "manifest": str(manifest)}
