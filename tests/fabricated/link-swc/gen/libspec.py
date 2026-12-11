"""Library fixtures for link-swc cases: sources, compc recipes, bad-SWC surgery."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import io
import re
import zipfile

FOO_AS = """package com.acme {
  public class Foo {
    public var label:String = "foo";
    public function Foo() {}
    public function hello(name:String):String { return "hi " + name + " " + label; }
  }
}
"""

BAR_AS = """package com.acme {
  public class Bar {
    public var foo:Foo;
    public function Bar() { foo = new Foo(); }
    public function twice(s:String):String { return foo.hello(s) + foo.hello(s); }
  }
}
"""

BAZ_AS = """package com.beta {
  import com.acme.Foo;
  public class Baz {
    public var foo:Foo;
    public function Baz() { foo = new Foo(); }
    public function greet(s:String):String { return foo.hello(s) + "!"; }
  }
}
"""

DUP_A_AS = """package com.d {
  public class Dup {
    public var a:int = 1;
    public function Dup() {}
  }
}
"""

DUP_B_AS = """package com.d {
  public class Dup {
    public var b:int = 2;
    public function Dup() {}
    public function extra():int { return b + 1; }
  }
}
"""

ONE_AS = """package com.c {
  public class One {
    public var two:Two;
    public function One() { two = new Two(); }
    public function name():String { return "one+" + two.name(); }
  }
}
"""

TWO_AS = """package com.c {
  public class Two {
    public var one:One;
    public function Two() { one = null; }
    public function name():String { return "two"; }
  }
}
"""

TWO_STUB_AS = """package com.c {
  public class Two {
    public function Two() {}
    public function name():String { return "two"; }
  }
}
"""

WIDGET_AS = """package com.rsl {
  public class Widget {
    public var w:int = 7;
    public function Widget() {}
    public function area():int { return w * w; }
  }
}
"""

NSAPI_AS = """package com.acme {
  public class NsApi {
    public var tag:String = "ns";
    public function NsApi() {}
    public function id(s:String):String { return tag + ":" + s; }
  }
}
"""

NS_MANIFEST = """<componentPackage>
  <component id="NsApi" class="com.acme.NsApi"/>
</componentPackage>
"""

HELPER_AS = """package com.dir {
  public class Helper {
    public var v:int = 3;
    public function Helper() {}
    public function triple(n:int):int { return n * 3 + v; }
  }
}
"""

EXTRA_CSS = """@namespace s "library://ns.adobe.com/flex/spark";
s|SkinnableContainer { skinClass: ClassReference(null); }
"""

GREETING_TXT = "hello from include-file fixture\n"

# name -> (sources {relpath: text}, compc argv tail, note). All builds run
# with -source-path=<staged src> staged by the asset builder; {SRC} and
# {OUT} are substituted at build time. "{PLUS}lib.swc" forms are substituted
# with the already-built fixture path.
LIBS: dict[str, tuple[dict[str, str], list[str], str]] = {
    "libA": (
        {"com/acme/Foo.as": FOO_AS, "com/acme/Bar.as": BAR_AS},
        ["-include-classes=com.acme.Foo,com.acme.Bar"],
        "two classes, one uses the other",
    ),
    "libB": (
        {"com/beta/Baz.as": BAZ_AS},
        ["{PLUS}libA.swc", "-include-classes=com.beta.Baz"],
        "Baz imports Foo; compiled with libA external (append form keeps playerglobal)",
    ),
    "libDup1": (
        {"com/d/Dup.as": DUP_A_AS},
        ["-include-classes=com.d.Dup"],
        "Dup variant A (var a)",
    ),
    "libDup2": (
        {"com/d/Dup.as": DUP_B_AS},
        ["-include-classes=com.d.Dup"],
        "Dup variant B (var b + extra); same def id as libDup1",
    ),
    "libCirc1stub": (
        {"com/c/One.as": ONE_AS, "com/c/Two.as": TWO_STUB_AS},
        ["-include-classes=com.c.One"],
        "bootstrap stub: One compiled against stub Two (not shipped)",
    ),
    "libCirc2": (
        {"com/c/Two.as": TWO_AS},
        ["{PLUS}libCirc1stub.swc", "-include-classes=com.c.Two"],
        "real Two compiled against stub One",
    ),
    "libCirc1": (
        {"com/c/One.as": ONE_AS},
        ["{PLUS}libCirc2.swc", "-include-classes=com.c.One"],
        "real One compiled against real Two (circular pair)",
    ),
    "libRsl": (
        {"com/rsl/Widget.as": WIDGET_AS},
        ["-include-classes=com.rsl.Widget"],
        "RSL fixture with digest (default compute-digest=true)",
    ),
    "libRslNodigest": (
        {"com/rsl/Widget.as": WIDGET_AS},
        ["-include-classes=com.rsl.Widget", "-compute-digest=false"],
        "RSL fixture without digest element",
    ),
    "libNs": (
        {"com/acme/NsApi.as": NSAPI_AS, "ns-manifest.xml": NS_MANIFEST},
        [
            "-compiler.namespaces.namespace+=http://acme.example.com/ns,ns-manifest.xml",
            "-include-namespaces+=http://acme.example.com/ns",
        ],
        "namespace manifest fixture",
    ),
    "libFile": (
        {
            "com/acme/Foo.as": FOO_AS,
            "data/greeting.txt": GREETING_TXT,
            "extra.css": EXTRA_CSS,
        },
        [
            "-include-classes=com.acme.Foo",
            "-include-file=GREETING,data/greeting.txt",
            "-include-stylesheet=EXTRA,extra.css",
        ],
        "include-file + include-stylesheet fixture",
    ),
    "libDir": (
        {"com/dir/Helper.as": HELPER_AS},
        ["-directory=true", "-include-sources=dirsrc-parent"],
        "directory-mode SWC (output is an expanded directory, not a .swc)",
    ),
}

# Libs shipped as assets (stub is build-only).
SHIPPED = [n for n in LIBS if n != "libCirc1stub"]

# Order that respects bootstrap deps.
BUILD_ORDER = [
    "libA", "libB", "libDup1", "libDup2", "libCirc1stub", "libCirc2",
    "libCirc1", "libRsl", "libRslNodigest", "libNs", "libFile", "libDir",
]


def bad_swc(kind: str, good: bytes) -> bytes:
    """Derive a broken SWC from good libA bytes (stdlib zip surgery)."""
    if kind == "circPi1":
        zin = zipfile.ZipFile(io.BytesIO(good))
        cat = zin.read("catalog.xml").decode()
        cat = cat.replace('<dep id="com.c:Two" type="s" />',
                          '<dep id="com.c:Two" type="i" />')
        cat = cat.replace('<dep id="com.c:Two" type="e" />', '')
        entries = {n: zin.read(n) for n in zin.namelist()}
        entries["catalog.xml"] = cat.encode()
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
            for n, b in entries.items():
                zout.writestr(n, b)
        return buf.getvalue()
    if kind == "circPi2":
        zin = zipfile.ZipFile(io.BytesIO(good))
        cat = zin.read("catalog.xml").decode()
        cat = cat.replace('<dep id="com.c:One" type="s" />',
                          '<dep id="com.c:One" type="i" />')
        cat = cat.replace('<dep id="com.c:One" type="e" />', '')
        entries = {n: zin.read(n) for n in zin.namelist()}
        entries["catalog.xml"] = cat.encode()
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
            for n, b in entries.items():
                zout.writestr(n, b)
        return buf.getvalue()
    if kind == "corrupt":
        return b"this is not a zip file at all, just text\n" * 4
    if kind == "trunc":
        return good[: len(good) // 2]
    zin = zipfile.ZipFile(io.BytesIO(good))
    entries = {n: zin.read(n) for n in zin.namelist()}
    if kind == "nocatalog":
        entries = {n: b for n, b in entries.items() if n != "catalog.xml"}
    elif kind == "badxml":
        cat = entries["catalog.xml"].decode()
        cut = cat.find("<libraries>")
        entries["catalog.xml"] = (cat[:cut] + "<libraries><oops").encode()
    elif kind == "dupdef":
        cat = entries["catalog.xml"].decode()
        i = cat.find('<script name="com/d/Dup"')
        if i < 0:
            i = cat.find("<script ")
        j = cat.find("</script>", i) + len("</script>")
        entries["catalog.xml"] = (cat[:j] + "\n      " + cat[i:j] + cat[j:]).encode()
    elif kind == "baddigest":
        cat = entries["catalog.xml"].decode()
        cat = re.sub(r'value="[0-9a-f]+"', 'value="' + "0" * 64 + '"', cat, count=1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "badversion":
        cat = entries["catalog.xml"].decode().replace(
            '<swc version="1.2" />', '<swc version="9.9" />', 1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "signed":
        cat = entries["catalog.xml"].decode().replace(
            'signed="false"', 'signed="true"', 1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "multidef":
        cat = entries["catalog.xml"].decode().replace(
            '<def id="com.acme:Foo" />',
            '<def id="com.acme:Foo" /> \n      <def id="com.acme:Extra" />', 1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "asi":
        import struct as _struct
        import zlib as _zlib
        zin = zipfile.ZipFile(io.BytesIO(good))
        # Valid Unix ASI extra fields (0x756e 'ux'): the reader's
        # AsiExtraField.parseFromLocalFileData expects CRC(4) + mode(2) +
        # linklen(4) + uid(2) + gid(2) and verifies the CRC, so build the
        # payload exactly that way (this exercises AsiExtraField instead
        # of erroring on CRC like a naive 8-byte payload does).
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
            for info in zin.infolist():
                tmp = (_struct.pack("<H", 0x81A4) + _struct.pack("<L", 0)
                       + _struct.pack("<H", 1000) + _struct.pack("<H", 1000))
                crc = _zlib.crc32(tmp) & 0xFFFFFFFF
                payload = _struct.pack("<L", crc) + tmp
                extra = (b"\x6e\x75" + _struct.pack("<H", len(payload))
                         + payload)
                zi = zipfile.ZipInfo(info.filename, date_time=info.date_time)
                zi.compress_type = zipfile.ZIP_DEFLATED
                zi.create_system = 3
                zi.external_attr = (0o644 << 16) | (info.external_attr & 0xFFFF)
                zi.extra = extra
                zout.writestr(zi, zin.read(info.filename))
        return buf.getvalue()
    elif kind == "asicrc":
        # Naive Unix ASI extra field (right tag, wrong shape): the reader
        # verifies the embedded CRC and fails with BadCRC.
        import zlib as _zlib2
        asi_extra = b"\x6e\x75\x04\x00\xe8\x03\xe8\x03"
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
            for n, b in entries.items():
                zi = zipfile.ZipInfo(n)
                zi.compress_type = zipfile.ZIP_DEFLATED
                zi.extra = asi_extra
                zi.CRC = _zlib2.crc32(b) & 0xFFFFFFFF
                zout.writestr(zi, b)
        return buf.getvalue()
    elif kind == "extraelem":
        cat = entries["catalog.xml"].decode().replace(
            "</libraries>",
            '  <frobnicate what="1">hello</frobnicate>\n  </libraries>', 1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "stored":
        import zlib as _zlib2
        zin = zipfile.ZipFile(io.BytesIO(good))
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_STORED) as zout:
            for info in zin.infolist():
                data = zin.read(info.filename)
                zi = zipfile.ZipInfo(info.filename,
                                     date_time=info.date_time)
                zi.compress_type = zipfile.ZIP_STORED
                zi.CRC = _zlib2.crc32(data) & 0xFFFFFFFF
                zout.writestr(zi, data)
        return buf.getvalue()
    elif kind == "emptyzip":
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED):
            pass
        return buf.getvalue()
    elif kind == "emptycatalog":
        entries["catalog.xml"] = b""
    elif kind == "emptydef":
        cat = entries["catalog.xml"].decode().replace(
            '<def id="com.acme:Foo" />', '<def />', 1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "feature":
        cat = entries["catalog.xml"].decode().replace(
            "<feature-files />",
            '<feature-files />\n    <feature-xyz name="x" />', 1)
        entries["catalog.xml"] = cat.encode()
    elif kind == "nofile":
        cat = entries["catalog.xml"].decode().replace(
            "</libraries>",
            '  </libraries>\n  <files>\n'
            '    <file path="MISSING" mod="1796965452911" />\n  </files>', 1)
        entries["catalog.xml"] = cat.encode()
    else:
        raise ValueError(f"unknown bad kind {kind}")
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
        for n, b in entries.items():
            zout.writestr(n, b)
    return buf.getvalue()


BAD_KINDS = ["corrupt", "trunc", "nocatalog", "badxml", "dupdef", "baddigest",
             "badversion", "signed", "multidef", "asi", "asicrc", "stored",
             "emptyzip", "emptycatalog", "emptydef", "feature", "nofile",
             "extraelem", "circPi1", "circPi2"]

BAD_BASE = {"circPi1": "libCirc1", "circPi2": "libCirc2"}
