"""Emit deterministic candidate AS3 cases to a scratch directory."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import argparse
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from common import full_file, main_class_name, rng_for  # noqa: E402
import invalid  # noqa: E402
import valid  # noqa: E402
import valid2  # noqa: E402
import valid3  # noqa: E402
import valid4  # noqa: E402

VALID_PER_BUILDER = 4
VALID2_PER_BUILDER = 4
VALID_COUNTS = {"misc": 5}
VALID3_COUNTS = {"bigsink": 3, "bindable2": 3, "proxy1": 2, "e4xr": 3,
                 "vector2": 2, "errors2": 2, "funcs": 2, "staticinit": 2, "dbg": 4,
                 "constbig": 2, "tokmix": 3, "incmore": 3, "docextra": 3, "strictx": 2}
VALID4_COUNTS = {"monster": 1, "exprchain": 2, "xmldeep": 2}
TARGET_PLAYER = "10.2"


def write_case(out: pathlib.Path, cid: str, main_src: str,
               extra: dict, flags: list) -> dict:
    d = out / cid
    d.mkdir(parents=True, exist_ok=True)
    cls = main_class_name(cid)
    (d / f"{cls}.as").write_text(main_src)
    for rel, text in extra.items():
        p = d / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    return {"id": cid, "main": f"{cls}.as", "flags": flags}


def emit_valid(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name in valid.BUILDERS:
        fn = valid.FN[name]
        for i in range(VALID_COUNTS.get(name, VALID_PER_BUILDER)):
            rng = rng_for("valid", name, str(i))
            cid = f"as3-v-{name}-{i:02d}"
            res = fn(rng)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            if isinstance(res, tuple) and res[0] in ("INCLUDE", "CONFIG"):
                kind, body = res
                main_src = full_file(cid, body)
                if kind == "INCLUDE":
                    extra = {"inc.as": "var INCV:int = %d;\nfunction incFn():int { return %d; }\n" % (i, i * 2)}
                    cands.append(write_case(out, cid, main_src, extra, base))
                else:
                    flags = base + [
                        "-define=CONFIG::DEBUG," + ("true" if i % 2 == 0 else "false"),
                        "-define=CONFIG::RELEASE," + ("false" if i % 2 == 0 else "true"),
                        "-define=CONFIG::NAME,'\"hi%d\"'" % i,
                    ]
                    cands.append(write_case(out, cid, main_src, {}, flags))
            else:
                body, extra = res
                cands.append(write_case(out, cid, full_file(cid, body), extra, base))
    return cands


def emit_valid2(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name in valid2.BUILDERS:
        fn = valid2.FN[name]
        for i in range(VALID2_PER_BUILDER):
            rng = rng_for("valid2", name, str(i))
            cid = f"as3-w-{name}-{i:02d}"
            res = fn(rng)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            if isinstance(res, tuple) and res[0] == "CONFIGX":
                main_src = full_file(cid, res[1])
                flags = base + [
                    "-define=CONFIG::A,true", "-define=CONFIG::B,false",
                    "-define=CONFIG::V,'\"x\"'",
                ]
                cands.append(write_case(out, cid, main_src, {}, flags))
            elif isinstance(res, tuple) and res[0] == "LINTWARN":
                cands.append(write_case(out, cid, full_file(cid, res[1]), {}, base))
            else:
                body, extra = res
                cands.append(write_case(out, cid, full_file(cid, body), extra, base))
    return cands


def emit_valid3(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name in valid3.BUILDERS:
        fn = valid3.FN[name]
        for i in range(VALID3_COUNTS[name]):
            rng = rng_for("valid3", name, str(i))
            cid = f"as3-y-{name}-{i:02d}"
            res = fn(rng)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            if isinstance(res, tuple) and res[0] == "DEBUG":
                _, body, extra = res
                flags = base + ["-debug=true"]
                cands.append(write_case(out, cid, full_file(cid, body), extra, flags))
            elif isinstance(res, tuple) and res[0] == "DOC":
                _, body, extra = res
                flags = base + ["-debug=true", "-compiler.doc=true"]
                cands.append(write_case(out, cid, full_file(cid, body), extra, flags))
            elif isinstance(res, tuple) and res[0] == "NOSTRICT":
                _, body = res[:2]
                flags = base + ["-strict=false"]
                cands.append(write_case(out, cid, full_file(cid, body), {}, flags))
            else:
                body, extra = res
                cands.append(write_case(out, cid, full_file(cid, body), extra, base))
    return cands


def emit_valid4(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name in valid4.BUILDERS:
        fn = valid4.FN[name]
        for i in range(VALID4_COUNTS[name]):
            rng = rng_for("valid4", name, str(i))
            cid = f"as3-y-{name}-{i:02d}"
            body, extra = fn(rng)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            cands.append(write_case(out, cid, full_file(cid, body), extra, base))
    return cands


def emit_invalid(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name, fn in invalid.BUILDERS:
        for i in range(2):
            cid = f"as3-i-{name}-{i:02d}"
            body, extra = fn(100 + i)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            if body == "SYNTAX_BRACE":
                main_src = full_file(cid, "trace(1);")
                main_src = main_src.rsplit("}", 1)[0]
            elif body == "SYNTAX_STRAY":
                main_src = full_file(cid, "trace(1);") + "\n@@@\n"
            else:
                main_src = full_file(cid, body)
            cands.append(write_case(out, cid, main_src, extra, base))
    return cands


def emit_invalid2(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name, fn in invalid.BUILDERS2:
        for i in range(2):
            cid = f"as3-x-{name}-{i:02d}"
            body, extra = fn(200 + i)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            cands.append(write_case(out, cid, full_file(cid, body), extra, base))
    return cands


def emit_invalid3(out: pathlib.Path) -> list[dict]:
    cands: list[dict] = []
    for name, fn in invalid.BUILDERS3:
        for i in range(2):
            cid = f"as3-z-{name}-{i:02d}"
            body, extra = fn(300 + i)
            base = [f"-target-player={TARGET_PLAYER}", "-use-network=false"]
            cands.append(write_case(out, cid, full_file(cid, body), extra, base))
    return cands


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    cands = (emit_valid(out) + emit_valid2(out) + emit_valid3(out) + emit_valid4(out)
             + emit_invalid(out) + emit_invalid2(out) + emit_invalid3(out))
    (out / "manifest.txt").write_text("\n".join(c["id"] for c in cands) + "\n")
    print(f"emitted {len(cands)} candidates to {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
