"""Round-3 valid AS3 cases: kitchen-sink, binding, proxy, XML, debug (stdlib)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

from common import cycle


PRELUDE = (
    "var a:int = 3;\nvar b:Number = 1.5;\nvar s:String = \"hi\";\n"
    "var o:Object = {p: 1, q: \"x\"};\nvar arr:Array = [3, 1, 2];\n"
    "var v:Vector.<int> = new Vector.<int>();\n"
    "var x:XML = <a><b id=\"1\">t1</b><b id=\"2\">t2</b></a>;\n"
    "var re:RegExp = /a+/g;\nvar d:Date = new Date(2020, 0, 1);\n"
    "var n:int = 0;\nvar t:* = undefined;\nvar sp:Sprite = this;\n"
)

POOL = [
    "a += 2; b *= a; n = a % 3; a <<= 1; a >>>= 1; a ^= b;",
    "s += \"!\"; s = s.split(\"i\").join(\"-\"); n = s.charCodeAt(0);",
    "arr.push(a); arr.pop(); arr.splice(0, 1); arr.sort(); n = arr.length;",
    "o.r = a; delete o.q; n = (\"p\" in o) ? 1 : 0;",
    "v.push(a); v.push(4); n = v.indexOf(4); v.splice(0, 1);",
    "n = x.b.length(); n = x..b.length(); n = x.b.(text() == \"t1\").length();",
    "re.lastIndex = 0; var m:Object = re.exec(\"aaab\"); n = (m == null) ? 0 : m[0].length;",
    "n = d.getFullYear() + d.getMonth(); b = Math.max(a, b) + Math.floor(1.9);",
    "n = int(b); b = Number(s.length); s = String(a); var bl:Boolean = Boolean(a);",
    "if (a > b) { n = 1; } else if (a < b) { n = 2; } else { n = 3; }",
    "n = (a > 0) ? ((b > 0) ? 10 : 20) : 30;",
    "var q:int = 0; while (q < 3) { q++; if (q == 2) continue; } n += q;",
    "var w2:int = 0; do { w2++; } while (w2 < 2); n += w2;",
    "for (var i:int = 0; i < 4; i++) { n += i; if (i == 2) break; }",
    "for (var k:String in o) { n += k.length; }",
    "for each (var e:int in arr) { n += e; }",
    "for each (var xv:XML in x.b) { n += xv.text().length(); }",
    "outer: for (var i2:int = 0; i2 < 3; i2++) { for (var j:int = 0; j < 3; j++) { if (j > i2) continue outer; n++; } }",
    "switch (s) { case \"hi\": n += 1; break; case \"hi!\": n += 2; break; default: n += 4; }",
    "switch (a % 3) { case 0: n += 1; break; case 1: case 2: n += 2; break; }",
    "try { throw new Error(\"e\" + n); } catch (er:Error) { n += 100; } finally { n += 1000; }",
    "try { try { throw 7; } catch (ei:int) { n += ei; } } catch (eo:*) { n += 1; }",
    "with (o) { n += p; }",
    "n += (typeof s == \"string\") ? 1 : 0; n += (typeof t == \"undefined\") ? 1 : 0;",
    "var u2:* = void 0; n += (u2 === undefined) ? 1 : 0;",
    "n += (sp is Sprite) ? 1 : 0; n += (sp as Sprite != null) ? 1 : 0;",
    "n = (a, b, 42); var c2:int = (a > 1 && b < 9) || (s == \"hi\") ? 5 : 6; n += c2;",
    "function dbl(z:int):int { return z * 2; } n += dbl(a);",
    "(function(z:int):void { n += z; })(9);",
    "var cl:Function = function(p1:int, ...r:Array):int { var tt:int = p1; for each (var ri:int in r) tt += ri; return tt; }; n += cl(1, 2, 3);",
    "function rec(z:int):int { if (z <= 0) return 0; return z + rec(z - 1); } n += rec(4);",
    "var fn2:Function = dbl; n += fn2(21);",
    "var er2:Error = new Error(\"m\", 5); n += er2.errorID;",
    "n += arguments.length;",
    "n += parseInt(\"17\") + parseFloat(\"2.5\");",
    "var nl:Namespace = new Namespace(\"http://e/z\"); n += 1;",
    "delete x.b[0]; x.c = \"nv\"; n += x.c.length();",
    "var al:XMLList = x.*; n += al.length();",
    "var at:XMLList = x.b.@id; n += at.length();",
    "n += Math.round(b * 10) + Math.ceil(1.1) + Math.abs(-3);",
    "t = null; n += (t == null) ? 1 : 0;",
    "var i3:int = ++a + --b + a++ + b--; n += i3;",
    "o.deep = {z: [1, 2, {w: 3}]}; n += o.deep.z[2].w;",
    "var s2:String = \"a,b,c\"; var parts:Array = s2.split(\",\"); n += parts.join(\"|\").length;",
    "var dt:Date = new Date(); n += (dt.getTime() > 0) ? 1 : 0;",
    "n += (this.x + this.y) > 0 ? 0 : 1;",
    "var oo:Object = new Object(); oo.k = new Array(1, 2); n += oo.k.length;",
    "var vv:Vector.<String> = new Vector.<String>(); vv.push(\"a\"); n += vv.length;",
    "var xx:XML = new XML(\"<r/>\"); n += xx.children().length();",
    "var st:String = x.toXMLString(); n += st.length;",
    "var cond:Boolean = !(a == b) && ~(a) != 0; n += cond ? 1 : 0;",
    "var dd:Date = new Date(2021, 11, 30, 23, 59, 59); n += dd.getHours();",
    "var stx:String = \"x\" + a + \"y\" + b; n += stx.length;",
    "var arr2:Array = arr.concat([9, 8]); n += arr2.length;",
    "var sl:Array = arr.slice(0, 2); n += sl.length;",
    "var jn:String = arr.join(\"|\"); n += jn.length;",
    "var ix:int = arr.indexOf(2); n += ix;",
    "arr.reverse(); n += arr[0];",
    "var o2:Object = {x: a, y: [1, {z: 2}]}; n += o2.y[1].z; for (var kk:String in o2) { n += kk.length; }",
    "var vv2:Vector.<Number> = new Vector.<Number>(); vv2.push(b); n += vv2[0];",
    "var vvs:String = v.join(\",\"); n += vvs.length;",
    "var ins:Boolean = (2 in arr); n += ins ? 1 : 0;",
    "var x2:XML = new XML(\"<r><i>5</i></r>\"); n += x2.i.text().length();",
    "var xl:XMLList = new XMLList(\"<a>1</a><a>2</a>\"); n += xl.length();",
    "var qn:QName = new QName(\"n\"); n += (qn.localName == \"n\") ? 1 : 0;",
    "x.appendChild(<e>9</e>); n += x.e.length();",
    "delete x.b[1]; n += x.b.length();",
    "var nm2:String = x.name().localName; n += nm2.length;",
    "var re2:RegExp = new RegExp(\"b+\", \"g\"); var mm2:Object = re2.exec(\"abb\"); n += (mm2 == null) ? 0 : 1;",
    "var sp2:Array = \"a1b2c3\".split(/\\d/); n += sp2.length;",
    "var rp:String = \"abc\".replace(/b/, \"B\"); n += rp.length;",
    "re.lastIndex = 2; n += re.lastIndex;",
    "var ch2:String = String.fromCharCode(65, 66); n += ch2.length;",
    "var up:String = s.toUpperCase(); var lo2:String = up.toLowerCase(); n += lo2.length;",
    "n += Math.abs(-a) + Math.ceil(b) + Math.floor(b) + Math.pow(2, 3);",
    "var sq:Number = Math.sqrt(16); n += sq;",
    "var mx:Number = Math.max(a, b, 9); var mn:Number = Math.min(a, b, -9); n += mx + mn;",
    "var nan2:Boolean = isNaN(b / 0); n += nan2 ? 1 : 0;",
    "var inf2:Boolean = !isFinite(1 / 0); n += inf2 ? 1 : 0;",
    "var hx:int = 0x10 + 0x20; n += hx;",
    "var oc2:int = 010 + 020; n += oc2;",
    "var ex2:Number = 2e3 + 1E-2; n += ex2;",
    "var dv:Number = 7 / 2; var md2:int = 7 % 3; n += dv + md2;",
    "var sh2:int = a << 2 >> 1 >>> 1; n += sh2;",
    "var bw2:int = (a & 6) | (a ^ 3); n += bw2;",
    "var cm2:int = (a, b, 7); n += cm2;",
    "label1: { n += 1; if (a > 100) break label1; n += 2; }",
    "var swv:int = a % 4; switch (swv) { case 0: n += 1; break; case 1: case 2: n += 2; break; default: n += 3; }",
    "try { var tv:int = int(\"x\"); n += tv; } catch (er2:Error) { n -= 1; }",
    "function inner1(p:int = 7):int { return p * 2; } n += inner1();",
    "function inner2(...r2:Array):int { return r2.length; } n += inner2(1, 2, 3, 4);",
    "var iife:int = (function():int { return 42; })(); n += iife;",
    "var af2:Function = function named2(z:int):int { return z + 1; }; n += af2(1);",
    "with (o) { n += p; }",
    "var del3:Boolean = delete o.p; n += del3 ? 1 : 0;",
    "var isnt2:Boolean = (o is Object) && !(o is String); n += isnt2 ? 1 : 0;",
    "var asv2:Object = o as Object; n += (asv2 != null) ? 1 : 0;",
    "var ag2:int = arguments.length; n += ag2;",
]


def v_bigsink(rng):
    idx = list(range(len(POOL)))
    for i in range(len(idx) - 1, 0, -1):
        j = rng.randrange(i + 1)
        idx[i], idx[j] = idx[j], idx[i]
    stmts = "\n".join(POOL[k] for k in idx[:60])
    return (PRELUDE + stmts + "\ntrace(a + b + s + n);", {})


def v_bindable2(rng):
    n = rng.randrange(50)
    body = (
        "var b:BE%d = new BE%d();\n"
        "b.addEventListener(\"change\", function(e:*):void { trace(\"got\"); });\n"
        "b.v = 5;\nb.w = 6;\ntrace(b.v + \":\" + BE%d.sv);" % (n, n, n)
    )
    files = {
        "BE%d.as" % n: "package {\nimport flash.events.Event;\n"
        "import flash.events.EventDispatcher;\n"
        "public class BE%d extends EventDispatcher {\n"
        '[Bindable(event="change")]\npublic var v:int = 0;\n'
        '[Bindable(event="change")]\npublic static var sv:int = 1;\n'
        "private var _w:int;\n"
        '[Bindable(event="change")]\npublic function get w():int { return _w; }\n'
        "public function set w(x:int):void { _w = x; dispatchEvent(new Event(\"change\")); }\n"
        "}\n}\n" % n,
    }
    return (body, files)


def v_proxy1(rng):
    body = 'var p:PX = new PX();\np["k"] = 7;\ntrace(p["k"] + ":" + ("k" in p));'
    files = {
        "PX.as": "package {\nimport flash.utils.Proxy;\nimport flash.utils.flash_proxy;\n"
        "public dynamic class PX extends Proxy {\n"
        "private var store:Object = {};\n"
        "flash_proxy override function getProperty(name:*):* { return store[name]; }\n"
        "flash_proxy override function setProperty(name:*, value:*):void { store[name] = value; }\n"
        "flash_proxy override function hasProperty(name:*):Boolean { return name in store; }\n"
        "}\n}\n",
    }
    return (body, files)


def v_e4xr(rng):
    style = cycle("v_e4xr", 3)
    if style == 0:
        body = (
            'var x:XML = <a><b id="1">t</b></a>;\n'
            "trace(x.attributes().length() + \":\" + x.children().length() + \":\" + x.parent().length());\n"
            "x.appendChild(<c>3</c>);\nx.prependChild(<z>0</z>);\n"
            "x.insertChildBefore(x.c[0], <m>2</m>);\n"
            "trace(x.normalize().toXMLString().length());"
        )
    else:
        body = (
            'var ns:Namespace = new Namespace("p", "http://e/p");\n'
            'var x:XML = <a xmlns:p="http://e/p\"><p:b>1</p:b></a>;\n'
            "x.addNamespace(ns);\n"
            "trace(x.inScopeNamespaces().length + \":\" + x.namespace().uri + \":\" + x.localName());\n"
            "x.setName(\"r\");\n"
            "trace(x.name() + \":\" + x.hasSimpleContent());"
        )
    return (body, {})


def v_vector2(rng):
    body = (
        "var h:VH = new VH();\n"
        "var w:Vector.<VH> = new Vector.<VH>();\nw.push(h);\n"
        "var fixed:Vector.<int> = new Vector.<int>(3, true);\n"
        "var conv:Vector.<int> = Vector.<int>([1, 2, 3]);\n"
        "trace(w.length + \":\" + fixed.length + \":\" + conv.join(\",\"));"
    )
    files = {
        "VH.as": "package {\npublic class VH {\npublic var v:int = 1;\n}\n}\n",
    }
    return (body, files)


def v_errors2(rng):
    body = (
        "try {\nthrow {code: 7};\n} catch (e:Object) {\ntrace(\"obj\");\n}\n"
        "try {\nthrow \"str\";\n} catch (e:String) {\ntrace(e);\n}\n"
        "trace(FinH.retFin(1) + \":\" + FinH.getStack());"
    )
    files = {
        "FinH.as": "package {\npublic class FinH {\n"
        "public static function retFin(x:int):int {\n"
        "try {\nreturn x * 2;\n} finally {\nx += 1;\n}\n}\n"
        "public static function getStack():String {\n"
        "try {\nthrow new Error(\"s\");\n} catch (e:Error) {\nreturn e.getStackTrace() == null ? \"none\" : \"stack\";\n}\n}\n"
        "}\n}\n",
    }
    return (body, files)


def v_funcs(rng):
    body = (
        "trace(SumAll.sumAll(1, 2, 3) + \":\" + SumAll.fact(5) + \":\" + SumAll.named(4));"
    )
    files = {
        "SumAll.as": "package {\npublic class SumAll {\n"
        "public static function sumAll(...args:Array):int {\n"
        "var t:int = 0;\nfor (var i:int = 0; i < args.length; i++) t += args[i];\nreturn t;\n}\n"
        "public static function fact(n:int):int { return n <= 1 ? 1 : n * fact(n - 1); }\n"
        "public static function named(x:int):int {\n"
        "var f:Function = function inner(y:int):int { return y * 3; };\nreturn f(x);\n}\n"
        "}\n}\n",
    }
    return (body, files)


def v_staticinit(rng):
    body = "trace(SI.a + \":\" + SI.b + \":\" + new SIKid(3).v);"
    files = {
        "SI.as": "package {\npublic class SI {\n"
        "public static var a:int = 10;\npublic static var b:int = a * 2;\n"
        "public static const C:String = \"c\";\n"
        "public static function f():int { return b; }\n}\n}\n",
        "SIKid.as": "package {\npublic class SIKid extends SI {\n"
        "public var v:int;\npublic function SIKid(x:int) { super(); v = x + SI.f(); }\n}\n}\n",
    }
    return (body, files)


def v_dbg(rng):
    n = rng.randrange(9)
    body = "var h:DH%d = new DH%d(%d);\ntrace(h.go(%d) + \":\" + DH%d.S);" % (n, n, n, n, n)
    files = {
        "DH%d.as" % n: "package {\npublic class DH%d {\n"
        "public static const S:String = \"s\";\nprivate var base:int;\n"
        "public function DH%d(x:int = 3) { base = x; }\n"
        "public function go(y:int):int {\n"
        "var t:int = base + y;\ntry {\nt += 1;\n} catch (e:Error) {\nt -= 1;\n} finally {\nt += 10;\n}\n"
        "return t;\n}\n}\n}\n" % (n, n),
    }
    return ("DEBUG", body, files)


def v_constbig(rng):
    n = rng.randrange(9)
    body = (
        "const A:int = 2 * 3 + 4 * 5 - 6 / 2;\n"
        "const B:Number = (1.5 + 2.5) * 3 - 4 / 8;\n"
        "const C:String = \"a\" + \"b\" + \"c\" + \"d\";\n"
        "const D:Boolean = (1 < 2) && (3 > 4) || !(5 == 6);\n"
        "const E:int = 0xFF + 010 + 10;\n"
        "const F:int = 1 << 4 | 3 & 7 ^ 2;\n"
        "const G:int = -5 + +3 + ~0;\n"
        "const H:Boolean = true ? false : true;\n"
        "const K:int = A + E + F + G;\n"
        "const AA:Array = [1, 2, 3];\n"
        "const OO:Object = {a: 1};\n"
        "const XX:XML = <a><b>1</b></a>;\n"
        "trace(A + B + C + D + E + F + G + H + K + AA.length + OO.a + XX.b);"
    )
    return (body, {})


def v_tokmix(rng):
    style = cycle("v_tokmix", 3)
    if style == 0:
        body = (
            "var a:Number = 10 / 2 / 5;\na /= 2;\n"
            "var b:Number = (a + 1) / (2 + 3);\n"
            "for (var i:int = 0; i < 10; i++) { a += i / 3; }\n"
            "while (a > 100) { a /= 2; }\n"
            "trace(a + \":\" + b);"
        )
    elif style == 1:
        body = (
            "var re:RegExp = /x+/g;\nvar b:Boolean = re.test(\"xxx\");\n"
            "var c:Array = \"a1b2\".split(/\\d/);\n"
            "if (/^a/.test(\"abc\")) { b = !b; }\n"
            "var e:Function = function():RegExp { return /z$/; };\n"
            "trace(b + \":\" + c.length + \":\" + e());"
        )
    else:
        body = (
            "var a:Number = 100;\nvar re:RegExp = /a+\\/b/;\n"
            "a = a / 2 / (1 + 1);\nvar hit:Boolean = re.test(\"aa/b\");\n"
            "var d:RegExp = a > 10 ? /q/ : /w/;\n"
            "trace(a + \":\" + hit + \":\" + d.source);"
        )
    return (body, {})


def v_incmore(rng):
    style = cycle("v_incmore", 3)
    if style == 0:
        body = "include 'incq.as'\ntrace(INCQ + \":\" + incqFn());"
        files = {"incq.as": "var INCQ:int = 3;\nfunction incqFn():int { return INCQ * 2; }\n"}
    elif style == 1:
        body = 'include "sub/inc2.as"\ntrace(INC2 + ":" + inc2Fn());'
        files = {"sub/inc2.as": "var INC2:int = 5;\nfunction inc2Fn():int { return INC2 + 1; }\n"}
    else:
        body = 'include "incf.as"\ntrace(incHelper(5) + ":" + INCW);'
        files = {"incf.as": "function incHelper(x:int):int { return x * 3; }\nvar INCW:int = 11;\n"}
    return (body, files)


def v_docextra(rng):
    n = rng.randrange(9)
    style = cycle("v_docextra", 3)
    if style == 0:
        doc = "/** Documented widget. @see flash.display.Sprite */"
    elif style == 1:
        doc = "/** Throws on bad input. @throws Error always */"
    else:
        doc = "/** Example use. @example trace(new DE%d()); */" % n
    body = "var d:DE%d = new DE%d();\ntrace(d.run(\"x\"));" % (n, n)
    files = {
        "DE%d.as" % n: "%s\npackage {\n/** Helper with docs. */\npublic class DE%d {\n"
        "/** Runs it.\n * @param s input\n * @return doubled\n */\n"
        "public function run(s:String):String { return s + s; }\n}\n}\n" % (doc, n),
    }
    return ("DOC", body, files)


def v_strictx(rng):
    n = rng.randrange(90) + 10
    body = (
        "var a:int = %d;\na += 2;\nvar s:String = \"x\" + a;\n"
        "try { throw new Error(\"e\"); } catch (e:Error) { a += 1; }\n"
        "for (var i:int = 0; i < 3; i++) { a += i; }\n"
        "trace(a + s);" % n
    )
    return ("NOSTRICT", body, {})



BUILDERS = [
    "bigsink", "bindable2", "proxy1", "e4xr", "vector2", "errors2",
    "funcs", "staticinit", "dbg", "constbig", "tokmix", "incmore",
    "docextra", "strictx",
]

FN = {
    "bigsink": v_bigsink, "bindable2": v_bindable2, "proxy1": v_proxy1,
    "e4xr": v_e4xr, "vector2": v_vector2, "errors2": v_errors2,
    "funcs": v_funcs, "staticinit": v_staticinit, "dbg": v_dbg,
    "constbig": v_constbig, "tokmix": v_tokmix, "incmore": v_incmore,
    "docextra": v_docextra, "strictx": v_strictx,
}
