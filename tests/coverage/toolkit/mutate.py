"""Deterministic mutation of existing case directories for guided coverage runs."""
from __future__ import annotations

import json
import pathlib
import random
import shutil

from . import common

SKIP_NAMES = {"case.json", "expect.json", "fingerprint.json"}
TEXT_SUFFIXES = {".as", ".mxml", ".css", ".xml", ".json", ".txt", ".properties"}
TOKEN_PAIRS = [
    ("true", "false"), ("false", "true"), ("null", "undefined"),
    ("==", "==="), ("<", ">"), ("&&", "||"),
]


def _mutable_files(case_dir: pathlib.Path) -> list[pathlib.Path]:
    files = []
    for path in sorted(case_dir.rglob("*")):
        if not path.is_file() or path.name in SKIP_NAMES:
            continue
        files.append(path)
    return files


def _mutate_text(data: bytes, rng: random.Random) -> tuple[bytes, str]:
    text = data.decode("utf-8", errors="ignore")
    lines = text.splitlines(keepends=True)
    kinds = ["delete-line", "duplicate-line", "truncate", "swap-token", "insert-garbage"]
    kind = rng.choice(kinds)
    if kind == "delete-line" and len(lines) > 1:
        idx = rng.randrange(len(lines))
        text = "".join(lines[:idx] + lines[idx + 1:])
    elif kind == "duplicate-line" and lines:
        idx = rng.randrange(len(lines))
        text = "".join(lines[:idx + 1] + [lines[idx]] + lines[idx + 1:])
    elif kind == "truncate":
        cut = max(1, len(text) // 8)
        text = text[:-cut]
    elif kind == "swap-token":
        for old, new in TOKEN_PAIRS:
            if old in text:
                text = text.replace(old, new, 1)
                break
        else:
            text += "\n#\n"
    else:
        pos = rng.randrange(len(text) + 1) if text else 0
        bad = rng.choice(["\x00", "<", "}", "\\", "\""])
        text = text[:pos] + bad + text[pos:]
        kind = "insert-garbage"
    return text.encode(), kind


def _mutate_bytes(data: bytes, rng: random.Random) -> tuple[bytes, str]:
    if not data:
        return b"\x00", "insert-byte"
    kind = rng.choice(["flip-byte", "truncate-bytes", "zero-byte"])
    out = bytearray(data)
    if kind == "flip-byte":
        idx = rng.randrange(len(out))
        out[idx] ^= 1 << rng.randrange(8)
    elif kind == "truncate-bytes":
        out = out[:max(1, len(out) - max(1, len(out) // 8))]
    else:
        idx = rng.randrange(len(out))
        out[idx] = 0
    return bytes(out), kind


def generate_mutants(sources: list[pathlib.Path], out_dir: pathlib.Path,
                     count: int = 4, seed: str = "coverage-mutate",
                     max_sources: int | None = None) -> dict:
    cases_out = out_dir / "cases"
    if cases_out.exists():
        shutil.rmtree(cases_out)
    cases_out.mkdir(parents=True)
    source_cases: list[pathlib.Path] = []
    for root in sources:
        if (root / "case.json").is_file():
            source_cases.append(root)
        elif root.is_dir():
            source_cases.extend(sorted(p for p in root.iterdir()
                                       if (p / "case.json").is_file()))
    source_cases = sorted({p.resolve() for p in source_cases})
    if max_sources is not None:
        source_cases = source_cases[:max_sources]
    manifest_rows = []
    for case_dir in source_cases:
        meta = json.loads((case_dir / "case.json").read_text())
        base_id = meta.get("id", case_dir.name)
        files = _mutable_files(case_dir)
        if not files:
            continue
        for idx in range(count):
            seed_int = common.stable_int(seed, base_id, idx)
            rng = random.Random(seed_int)
            chosen = files[rng.randrange(len(files))]
            rel = chosen.relative_to(case_dir)
            raw = chosen.read_bytes()
            if chosen.suffix.lower() in TEXT_SUFFIXES:
                mutated, kind = _mutate_text(raw, rng)
            else:
                mutated, kind = _mutate_bytes(raw, rng)
            mid = f"mut-{base_id}-{idx:02d}"
            dest = cases_out / mid
            common.copy_case_inputs(case_dir, dest)
            (dest / rel).write_bytes(mutated)
            m2 = dict(meta)
            m2["id"] = mid
            m2["note"] = f"{meta.get('note', '')} [mutation {idx}: {kind} on {rel}]".strip()
            (dest / "case.json").write_text(json.dumps(m2, indent=2) + "\n")
            manifest_rows.append({"id": mid, "source": base_id,
                                  "file": rel.as_posix(), "kind": kind})
    manifest = out_dir / "mutations.tsv"
    manifest.write_text("id\tsource\tfile\tkind\n" + "".join(
        f"{r['id']}\t{r['source']}\t{r['file']}\t{r['kind']}\n" for r in manifest_rows))
    return {"sources": len(source_cases), "mutants": len(manifest_rows),
            "cases_dir": str(cases_out), "manifest": str(manifest)}
