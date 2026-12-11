"""Emit deterministic candidate css-media cases to a scratch directory."""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from assets import JPG_BYTES, MP3_BYTES, STEREO_MP3_BYTES, fxg_doc, gif_bytes  # noqa: E402
from assets import pbj_bytes, png_bytes, svg_doc, swf_with_symbols  # noqa: E402
from common import rng_for  # noqa: E402
import css_invalid  # noqa: E402
import css_valid  # noqa: E402
import fxg_gen  # noqa: E402
import media_invalid  # noqa: E402
import media_valid  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parents[4]
SUBSET_TTF = (REPO / "tests" / "fabricated" / "css-media" / "assets" / "noto-sub.ttf").read_bytes()
EXCLUSION_PBJ = (REPO / "tests" / "fabricated" / "css-media" / "assets" / "exclusion.pbj").read_bytes()


def resolve(value):
    if isinstance(value, bytes):
        return value
    if not isinstance(value, str):
        return value
    if value == "PNG":
        return png_bytes(2, 2, (255, 0, 0))
    if value == "PNG64":
        return png_bytes(64, 48, (0, 128, 255))
    if value == "PNGA":
        return png_bytes(4, 4, (255, 0, 0), alpha=True)
    if value == "PNGGRAY":
        return png_bytes(4, 4, (128, 0, 0), gray=True)
    if value == "MP3STEREO":
        return STEREO_MP3_BYTES
    if value == "SWF6":
        return swf_with_symbols(["SymSix"], version=6)
    if value == "JPG":
        return JPG_BYTES
    if value == "GIF":
        return gif_bytes()
    if value == "MP3":
        return MP3_BYTES
    if value == "TTF":
        return SUBSET_TTF
    if value == "TTF_AS_OTF":
        return SUBSET_TTF
    if value == "SWF1":
        return swf_with_symbols(["SymOne"])
    if value == "SWF2":
        return swf_with_symbols(["SymA", "SymB"])
    if value == "TRUNCPNG":
        raw = png_bytes()
        return raw[: len(raw) // 2]
    if value == "TRUNCJPG":
        return JPG_BYTES[: len(JPG_BYTES) // 2]
    if value == "TRUNCMP3":
        return MP3_BYTES[: len(MP3_BYTES) // 3]
    if value == "GARBAGEFONT":
        return b"not-a-font-at-all\x00\x01\x02"
    if value == "PBJ0":
        return pbj_bytes(0)
    if value == "PBJ1":
        return pbj_bytes(1)
    if value == "PBJREAL":
        return EXCLUSION_PBJ
    if value == "MP3GARBAGE":
        return b"This is not an mp3 file at all, just text. " * 4
    if value.startswith("BIN:"):
        return value[4:].encode()
    if value.startswith("SVG"):
        return svg_doc(int(value[3:])).encode()
    return value.encode()


def emit(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []

    def add(cid: str, res: tuple) -> None:
        files, main, argv = res
        d = out / cid
        d.mkdir(parents=True, exist_ok=True)
        for rel, val in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            data = resolve(val)
            p.write_bytes(data if isinstance(data, bytes) else data.encode())
        cands.append({"id": cid, "main": main, "argv": argv})

    for name, fn in css_valid.BUILDERS.items():
        for i in range(2):
            rng = rng_for("css-valid", name, str(i))
            add("cm-v-%s-%02d" % (name, i), fn(rng))
    for name, fn in css_invalid.BUILDERS.items():
        for i in range(2):
            rng = rng_for("css-invalid", name, str(i))
            add("cm-i-%s-%02d" % (name, i), fn(rng))
    for name, fn in media_valid.BUILDERS.items():
        if name == "svg":
            continue
        for i in range(2):
            rng = rng_for("media-valid", name, str(i))
            add("cm-v-%s-%02d" % (name, i), fn(rng))
    for v in range(22):
        rng = rng_for("media-valid", "svg", str(v))
        add("cm-v-svg-%02d" % v, media_valid.b_svg(rng, v))
    for name, fn in media_invalid.BUILDERS.items():
        for i in range(2):
            rng = rng_for("media-invalid", name, str(i))
            add("cm-i-%s-%02d" % (name, i), fn(rng))
    for v in range(24):
        rng = rng_for("fxg", "fxg", str(v))
        add("cm-v-fxg-%02d" % v, fxg_gen.b_fxg(rng, v, "2.0"))
    for v in range(3):
        rng = rng_for("fxg", "fxg-v1", str(v))
        add("cm-v-fxgv1-%02d" % v, fxg_gen.b_fxg_v1(rng, v))
    for name in ("fxg-bad-xml", "fxg-bad-elem", "fxg-bad-attr", "fxg-bad-ver"):
        fn = fxg_gen.BUILDERS[name]
        for i in range(2):
            rng = rng_for("fxg", name, str(i))
            add("cm-i-%s-%02d" % (name, i), fn(rng))
    (out / "manifest.json").write_text(json.dumps(cands, indent=1) + "\n")
    print("emitted %d candidates to %s" % (len(cands), out))
    return cands


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    emit(pathlib.Path(args.out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
