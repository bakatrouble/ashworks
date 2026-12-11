"""Round-2 valid AS3 cases targeting top uncovered methods (stdlib only)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

from common import cycle


def v_defaultargs(rng):
    n = rng.randrange(10)
    body = (
        "var h:Helper%d = new Helper%d(%d);\n"
        "trace(h.sum() + \":\" + h.sum(1) + \":\" + h.sum(1, 2, 3) + \":\" + Helper%d.stat() + \":\" + Helper%d.stat(7));"
        % (n, n, n, n, n)
    )
    files = {
        "Helper%d.as" % n: "package {\npublic class Helper%d {\n"
        "private var base:int;\n"
        "public function Helper%d(b:int = %d) { base = b; }\n"
        "public function sum(a:int = 1 + 2, b:int = 5, ...rest:Array):int {\n"
        "var t:int = a + b;\nfor each (var x:int in rest) t += x;\nreturn t;\n}\n"
        "public static function stat(s:String = \"xy\", t:int = 4):String { return s + t; }\n"
        "}\n}\n" % (n, n, n),
    }
    return (body, files)


def v_numbers(rng):
    style = cycle("v_numbers", 4)
    if style == 0:
        body = (
            "var h:int = 0xFF;\nvar o:int = 0777;\nvar e:Number = 1.5e-3;\n"
            "var big:Number = 1e21;\nvar neg: Number = -0.0;\n"
            'trace(h + ":" + o + ":" + e + ":" + big + ":" + (1/3) + ":" + (0/0) + ":" + (1/0));'
        )
    elif style == 1:
        body = (
            "var a:int = int.MAX_VALUE;\nvar b:uint = uint.MAX_VALUE;\n"
            "var c:Number = 7 % 3;\nvar d:int = 1;\n"
            "d += 2; d -= 1; d *= 5; d /= 2; d %= 4; d <<= 1; d >>= 1; d >>>= 1; d &= 6; d |= 1; d ^= 3;\n"
            "trace(a + \":\" + b + \":\" + c + \":\" + d);"
        )
    elif style == 2:
        body = (
            "var f:Number = .5;\nvar g:Number = 5.;\nvar h:Number = 0.1 + 0.2;\n"
            "trace(f + \":\" + g + \":\" + h + \":\" + Math.round(h * 10) + \":\" + (2 == 2.0));"
        )
    else:
        body = (
            "var n:Number = Number(\"12.5\");\nvar i:int = parseInt(\"0x10\");\n"
            'trace(n + ":" + i + ":" + isNaN(n) + ":" + isFinite(i) + ":" + String(255));'
        )
    return (body, {})


def v_strings(rng):
    style = cycle("v_strings", 3)
    if style == 0:
        body = (
            'var s:String = "A\\x41\\n\\t\\"q\\"\\\\\\u0041";\n'
            "trace(s.length + \":\" + s.charAt(0) + \":\" + s.charCodeAt(1));"
        )
    elif style == 1:
        body = (
            'var s:String = "  hello world  ";\n'
            "trace(s.split(\" \").length + \":\" + s.slice(2, 7) + \":\" + s.substr(2, 3) + \":\" + s.indexOf(\"o\"));"
        )
    else:
        body = (
            "var c:String = String.fromCharCode(72, 105);\n"
            'var m:String = "abc".replace("b", "B").toUpperCase();\n'
            "trace(c + \":\" + m + \":\" + m.toLowerCase() + \":\" + (\"a\" < \"b\"));"
        )
    return (body, {})


def v_doccomments(rng):
    n = rng.randrange(50)
    tag = ["@private", "@example trace(1);", "@throws Error", "@see flash.display.Sprite"][cycle("v_doccomments", 4)]
    body = "var h:Doc%d = new Doc%d();\ntrace(h.go(1));" % (n, n)
    files = {
        "Doc%d.as" % n: "/** Documented helper. %s */\npackage {\n/** Helper class. */\n"
        "public class Doc%d {\n/** Runs it.\n * @param x input\n * @return output\n */\n"
        "[Bindable]\npublic function go(x:int):int { return x * 2; }\n}\n}\n" % (tag, n),
    }
    return (body, files)


def v_flexmeta(rng):
    pick_ = cycle("v_flexmeta", 4)
    n = rng.randrange(50)
    if pick_ == 0:
        meta = '[Event(name="done", type="flash.events.Event")]'
        extra_host = {}
    elif pick_ == 1:
        meta = '[Style(name="pad", type="Number")]'
        extra_host = {}
    elif pick_ == 2:
        meta = '[HostComponent("HComp%d")]' % n
        extra_host = {
            "HComp%d.as" % n: "package {\nimport flash.display.Sprite;\n"
            "public class HComp%d extends Sprite {\n}\n}\n" % n,
        }
    else:
        meta = '[SkinState("up")]'
        extra_host = {}
    body = "var w:W%d = new W%d();\ntrace(w.x);" % (n, n)
    files = {
        "W%d.as" % n: "package {\n%s\npublic class W%d {\npublic var x:int = 1;\n}\n}\n" % (meta, n),
    }
    files.update(extra_host)
    return (body, files)
    files = {
        "W%d.as" % n: "package {\n%s\npublic class W%d {\npublic var x:int = 1;\n}\n}\n" % (meta, n),
    }
    return (body, files)


def v_configx(rng):
    style = cycle("v_configx", 3)
    if style == 0:
        body = 'trace(CONFIG::A && CONFIG::B ? "both" : "not");'
    elif style == 1:
        body = 'if (!CONFIG::A) { trace("na"); } else if (CONFIG::V == "x") { trace("vx"); } else { trace("o"); }'
    else:
        body = 'var s:String = CONFIG::V;\nCONFIG::A { trace("a:" + s); }\nCONFIG::B { trace("never"); }'
    return ("CONFIGX", body)


def v_flow(rng):
    style = cycle("v_flow", 3)
    if style == 0:
        body = (
            "var w:int = 0;\ndo { w++; if (w == 1) continue; } while (w < 3);\n"
            "var t:int = 0;\nwhile (t < 2) { t++; }\n"
            "var c:int = 0;\nfor (;;) { c++; if (c >= 2) break; }\n"
            "trace(w + \":\" + t + \":\" + c);"
        )
    elif style == 1:
        body = (
            "var a:int = 1, b:int = 2, c:int = 3;\n"
            "var r:String = a > b ? \"g\" : b > c ? \"m\" : \"s\";\n"
            "var s:int = (a, b, c);\n"
            "var ok:Boolean = (a < b) && (b < c) || (a == c);\n"
            "trace(r + \":\" + s + \":\" + ok);"
        )
    else:
        body = (
            "var n:int = %d;\nvar r:String = \"\";\n"
            "if (n == 0) { r = \"z\"; } else if (n == 1) { r = \"o\"; } else { r = \"x\"; }\n"
            "switch (n %% 2) { case 0: r += \"e\"; break; default: r += \"d\"; }\n"
            "trace(r);" % rng.randrange(4)
        )
    return (body, {})


def v_unary(rng):
    body = (
        "var o:Object = {p: 5};\nvar t1:String = typeof o;\nvar t2:String = typeof typeof 1;\n"
        "var u:int = -o.p;\nvar v:int = +o.p;\nvar w:int = ~o.p;\nvar b:Boolean = !o.p;\n"
        "var vv:* = void o.p;\nvar pre:int = ++o.p;\nvar post:int = o.p++;\n"
        "trace(t1 + \":\" + t2 + \":\" + u + \":\" + pre + \":\" + post + \":\" + (vv === undefined));"
    )
    return (body, {})


def v_consts(rng):
    style = cycle("v_consts", 3)
    if style == 0:
        body = (
            "const A:int = 2 * 3 + 1;\nconst S:String = \"a\" + \"b\";\n"
            "const B:Boolean = true && !false;\nconst T:String = typeof 1;\n"
            "trace(A + \":\" + S + \":\" + B + \":\" + T);"
        )
    elif style == 1:
        body = (
            "const X:int = 10;\nconst Y:int = X * 2;\nconst Z:int = Y > X ? Y : X;\n"
            "trace(X + \":\" + Y + \":\" + Z);"
        )
    else:
        body = (
            "const N:Number = 1.5 + 2.5;\nconst D:int = 7 % 3;\nconst C:String = String(255);\n"
            "trace(N + \":\" + D + \":\" + C);"
        )
    return (body, {})


def v_embed(rng):
    n = rng.randrange(9)
    body = "var a:Pin%d = new Pin%d();\ntrace(a.asset());" % (n, n)
    files = {
        "Pin%d.as" % n: "package {\npublic class Pin%d {\n"
        '[Embed(source="asset%d.txt", mimeType="application/octet-stream")]\n'
        "public var Data:Class;\n"
        "public function asset():String { return \"ok\"; }\n}\n}\n" % (n, n),
        "asset%d.txt" % n: "tiny asset %d\n" % n,
    }
    return (body, files)


def v_ifacex(rng):
    body = "var x:IMid = new Impl();\nx.setName(\"n\");\ntrace(x.getName() + \":\" + x.base());"
    files = {
        "IBase.as": "package {\npublic interface IBase {\n"
        "function base():String;\nfunction get myProp():int;\nfunction set myProp(v:int):void;\n}\n}\n",
        "IMid.as": "package {\npublic interface IMid extends IBase {\n"
        "function getName():String;\nfunction setName(s:String):void;\n}\n}\n",
        "IExtra.as": "package {\npublic interface IExtra {\nfunction extra():int;\n}\n}\n",
        "Impl.as": "package {\npublic class Impl implements IMid, IExtra {\n"
        "private var _n:String;\nprivate var _p:int;\n"
        'public function base():String { return "b"; }\n'
        "public function get myProp():int { return _p; }\n"
        "public function set myProp(v:int):void { _p = v; }\n"
        'public function getName():String { return _n; }\n'
        "public function setName(s:String):void { _n = s; }\n"
        "public function extra():int { return 1; }\n}\n}\n",
    }
    return (body, files)


def v_e4xx(rng):
    style = cycle("v_e4xx", 3)
    if style == 0:
        body = (
            "var x:XML = <a><!-- c --><b>1</b><?p q?><![CDATA[raw<>]]><b>2</b></a>;\n"
            "trace(x.b.length() + \":\" + x.*.length());"
        )
    elif style == 1:
        body = (
            'var x:XML = <a><b>1</b></a>;\ndelete x.b[0];\n'
            'x.c = "new";\nx.appendChild(<d>4</d>);\n'
            "trace(x.c + \":\" + x.d + \":\" + x..*.length());"
        )
    else:
        body = (
            'var q:QName = new QName("http://e/n", "b");\n'
            'var x:XML = <a xmlns:n="http://e/n"><n:b>1</n:b></a>;\n'
            "trace(x.child(q).length() + \":\" + x.elements().length());"
        )
    return (body, {})


def v_except(rng):
    n = rng.randrange(9)
    body = (
        "try {\nthrow new Custom%d(\"boom\");\n} catch (e:Custom%d) {\n"
        "trace(e.kind());\n} catch (e:Error) {\ntrace(\"err:\" + e.message);\n} finally {\ntrace(\"fin\");\n}\n"
        "trace(Stack%d.run());" % (n, n, n)
    )
    files = {
        "Custom%d.as" % n: "package {\npublic class Custom%d extends Error {\n"
        'public function Custom%d(m:String) { super(m); }\n'
        'public function kind():String { return "custom:" + message; }\n}\n}\n' % (n, n),
        "Stack%d.as" % n: "package {\npublic class Stack%d {\n"
        "public static function run():String {\n"
        "try {\nthrow new Error(\"s\");\n} catch (e:Error) {\nreturn \"caught\";\n}\n}\n}\n}\n" % n,
    }
    return (body, files)


def v_namespacesx(rng):
    body = (
        "use namespace nsP;\nuse namespace nsQ;\n"
        "var a:H1 = new H1();\nvar b:H2 = new H2();\n"
        "trace(a.get() + \":\" + b.nsQ::get() + \":\" + a.nsP::get());"
    )
    files = {
        "nsP.as": "package {\npublic namespace nsP;\n}\n",
        "nsQ.as": "package {\npublic namespace nsQ;\n}\n",
        "H1.as": "package {\npublic class H1 {\nnsP function get():int { return 1; }\n}\n}\n",
        "H2.as": "package {\npublic class H2 {\nnsQ function get():int { return 2; }\n}\n}\n",
    }
    return (body, files)


def v_lintshapes(rng):
    v_lintshapes.n = getattr(v_lintshapes, "n", 0)
    style = v_lintshapes.n % 3
    v_lintshapes.n += 1
    if style == 0:
        body = "var x:int = 0;\nif (x = 1) {\ntrace(\"one\");\n} else {\ntrace(\"other\");\n}"
    elif style == 1:
        body = "trace(\"before\");\nreturn;\ntrace(\"after\");"
    else:
        body = "function dup2(a:int, a:int):int { return a; }\ntrace(dup2(1, 2));"
    return ("LINTWARN", body)


BUILDERS = [
    "defaultargs", "numbers", "strings", "doccomments", "flexmeta", "configx",
    "flow", "unary", "consts", "embed", "ifacex", "e4xx", "except",
    "namespacesx", "lintshapes",
]

FN = {
    "defaultargs": v_defaultargs, "numbers": v_numbers, "strings": v_strings,
    "doccomments": v_doccomments, "flexmeta": v_flexmeta, "configx": v_configx,
    "flow": v_flow, "unary": v_unary, "consts": v_consts, "embed": v_embed,
    "ifacex": v_ifacex, "e4xx": v_e4xx, "except": v_except,
    "namespacesx": v_namespacesx, "lintshapes": v_lintshapes,
}
