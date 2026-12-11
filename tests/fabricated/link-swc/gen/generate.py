"""Emit deterministic candidate link-swc cases to a scratch directory."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import argparse
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import invalid  # noqa: E402
import invalid2  # noqa: E402
import invalid3  # noqa: E402
import invalid5  # noqa: E402
import invalid8  # noqa: E402
import invalid9  # noqa: E402
import libspec  # noqa: E402
import valid  # noqa: E402
import valid2  # noqa: E402
import valid3  # noqa: E402
import valid4  # noqa: E402
import valid5  # noqa: E402
import valid6  # noqa: E402
import valid7  # noqa: E402
import valid8  # noqa: E402
import valid9  # noqa: E402
import valid10  # noqa: E402
import validc  # noqa: E402
from common import ASSETS, FLEX_HOME, rng_for  # noqa: E402


def _builders(mod):
    return mod.BUILDERS


def resolve(value, liba: bytes):
    if isinstance(value, bytes):
        return value
    if not isinstance(value, str):
        return value
    if value.startswith("SWC:"):
        return (ASSETS / (value[4:] + ".swc")).read_bytes()
    if value.startswith("ASSET:"):
        return (ASSETS / value[6:]).read_bytes()
    if value.startswith("LIBSRC:"):
        lib, rel = value[7:].split("/", 1)
        return libspec.LIBS[lib][0][rel].encode()
    if value.startswith("BAD:"):
        base = libspec.BAD_BASE.get(value[4:], "libA")
        return libspec.bad_swc(value[4:], (ASSETS / (base + ".swc")).read_bytes())
    return value.encode()


def emit(out: pathlib.Path) -> list[dict]:
    liba = (ASSETS / "libA.swc").read_bytes()
    cands: list[dict] = []

    def add(cid: str, res: tuple, tool: str, is_valid: bool) -> None:
        files, main, argv, _tool, opts = res
        d = out / cid
        d.mkdir(parents=True, exist_ok=True)
        for rel, val in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            data = resolve(val, liba)
            p.write_bytes(data if isinstance(data, bytes) else data.encode())
        argv = [a.replace("<FLEX>", FLEX_HOME) for a in argv]
        cands.append({"id": cid, "tool": tool, "main": main, "argv": argv,
                      "opts": opts, "valid": is_valid})

    for name, fn in _builders(valid).items():
        for i in range(2):
            rng = rng_for("link-valid", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(validc).items():
        for i in range(2):
            rng = rng_for("link-valid", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            add(f"ls-c-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(valid2).items():
        for i in range(2):
            rng = rng_for("link-valid2", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(valid3).items():
        for i in range(2):
            rng = rng_for("link-valid3", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(valid4).items():
        for i in range(2):
            rng = rng_for("link-valid4", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(valid5).items():
        for i in range(2):
            rng = rng_for("link-valid5", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(valid6).items():
        for i in range(2):
            rng = rng_for("link-valid6", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(valid7).items():
        for i in range(2):
            rng = rng_for("link-valid7", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in valid7.IBUILDERS.items():
        for i in range(2):
            rng = rng_for("link-invalid7", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            add(f"ls-i-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in _builders(valid8).items():
        for i in range(2):
            rng = rng_for("link-valid8", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(invalid8).items():
        for i in range(2):
            rng = rng_for("link-invalid8", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "i"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in _builders(valid9).items():
        for i in range(2):
            rng = rng_for("link-valid9", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in _builders(invalid9).items():
        for i in range(2):
            rng = rng_for("link-invalid9", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "i"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in valid10.BUILDERS.items():
        for i in range(2):
            rng = rng_for("link-valid10", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "v"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, True)
    for name, fn in valid10.IBUILDERS.items():
        for i in range(2):
            rng = rng_for("link-invalid10", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            add(f"ls-i-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in _builders(invalid).items():
        for i in range(2):
            rng = rng_for("link-invalid", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "i"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in _builders(invalid2).items():
        for i in range(2):
            rng = rng_for("link-invalid2", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "i"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in _builders(invalid3).items():
        for i in range(2):
            rng = rng_for("link-invalid3", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "i"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    for name, fn in _builders(invalid5).items():
        for i in range(2):
            rng = rng_for("link-invalid5", name, str(i))
            files, main, argv, tool, opts = fn(rng)
            tag = "c" if tool == "compc" else "i"
            add(f"ls-{tag}-{name}-{i:02d}", (files, main, argv, tool, opts),
                tool, False)
    (out / "manifest.json").write_text(json.dumps(cands, indent=1) + "\n")
    print(f"emitted {len(cands)} candidates to {out}")
    return cands


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    emit(pathlib.Path(args.out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
