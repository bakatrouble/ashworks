#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Eleventh-round cli-config cases: a version-gated SWC dependency.

The bundled library.swf carries a real ABC (extracted once from a
reference compile of the fixed VerLib.as source below; verified
byte-identical across two reference runs) so the SWC reader resolves the
VerLib script; the catalog declares minimumSupportedVersion 99.0.0 in the
real schema (<versions><flex minimumSupportedVersion=.../>), which trips
the PreLink dependency version check.

Only the standard library is used.

Usage: uv run --script round11.py --out <staging-dir>
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from common import write_case  # noqa: E402

# ABC of `package { public class VerLib { public var x:String = "v"; } }`
# compiled by the reference without -debug (no paths/timestamps inside).
VERLIB_ABC = (
    b"\x10\x00.\x00\x00\x00\x00\x07\x00\x06VerLib\x06Object\x01x\x06String"
    b"\x01v\x03\x16\x01\x18\x02\x00\x05\x07\x01\x02\x07\x01\x03\x07\x01\x04"
    b"\x07\x01\x05\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01"
    b"\x01\x02\t\x02\x00\x01\x01\x03\x00\x00\x04\x06\x01\x00\x00\x01\x02\x01"
    b"\x01\x04\x01\x00\x03\x00\x01\x01\x03\x04\x03\xd00G\x00\x00\x01\x01\x01"
    b"\x04\x05\x06\xd00\xd0I\x00G\x00\x00\x02\x02\x01\x01\x03\x0f\xd00e\x00`"
    b"\x020`\x02X\x00\x1dh\x01G\x00\x00"
)

VERLIB_CATALOG = """<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions>
    <swc version="1.2"/>
    <flex version="4.16.1" build="20171115" minimumSupportedVersion="99.0.0"/>
  </versions>
  <features><feature-script-deps/><feature-files/></features>
  <libraries><library path="library.swf"><script name="VerLib" mod="123" width="100"><def id="VerLib"/></script></library></libraries>
  <files></files>
</swc>
"""

USE_EXTENDS = """package {
public class UseVerLib3 extends VerLib {
    public function UseVerLib3() {}
}
}
"""

USE_MEMBER = """package {
import VerLib;
public class UseVerLib2 {
    public var v:VerLib;
    public function UseVerLib2() {}
}
}
"""


def verlib_swc() -> bytes:
    import io
    import struct
    import zipfile
    name = b"VerLib\x00"
    doabc_body = struct.pack("<I", 0) + name + VERLIB_ABC
    tags = struct.pack("<H", (69 << 6) | 4) + b"\x00\x00\x00\x00"
    tags += (struct.pack("<H", (82 << 6) | 0x3F)
             + struct.pack("<I", len(doabc_body)) + doabc_body)
    tags += struct.pack("<H", (1 << 6) | 0) + struct.pack("<H", 0)
    body = b"\x00" + struct.pack("<HH", 1, 1) + tags
    swf = b"FWS" + struct.pack("B", 9) + struct.pack("<I", 8 + len(body)) + body
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("catalog.xml", VERLIB_CATALOG)
        z.writestr("library.swf", swf)
    return buf.getvalue()


def emit(root: Path) -> int:
    n = 0

    def add(cid: str, args: list[str], note: str = "",
            files: dict | None = None, main: str | None = "Hello.as") -> None:
        nonlocal n
        from common import HELLO_AS  # noqa: E402
        body = dict(files or {})
        if main and main not in body:
            body[main] = HELLO_AS
        write_case(root, cid, body, args, note, main)
        n += 1

    swc = verlib_swc()
    add("k01-verlib-extends",
        ["-compiler.library-path=verlib.swc"],
        "inheritance from a future-versioned swc",
        {"verlib.swc": swc, "UseVerLib3.as": USE_EXTENDS}, "UseVerLib3.as")
    add("k02-verlib-member",
        ["-compiler.library-path=verlib.swc"],
        "member typed by a future-versioned swc",
        {"verlib.swc": swc, "UseVerLib2.as": USE_MEMBER}, "UseVerLib2.as")
    return n


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    n = emit(Path(args.out))
    print(f"wrote {n} round-11 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
