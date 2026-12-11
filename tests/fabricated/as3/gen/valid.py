"""Valid AS3 feature cases. Each builder returns (main_body, extra_files)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

from common import cycle, pick


def v_classes(rng):
    body = (
        "import helpers.A;\nimport helpers.B;\n"
        "var a:A = new A();\nvar b:B = new B();\n"
        "trace(a.who() + b.who());"
    )
    files = {
        "helpers/A.as": "package helpers {\npublic class A {\n"
        'public function who():String { return "a"; }\n}\n}\n',
        "helpers/B.as": "package helpers {\npublic class B extends A {\n"
        'override public function who():String { return "b" + super.who(); }\n}\n}\n',
    }
    return (body, files)


def v_interfaces(rng):
    body = 'var p:P = new Q();\ntrace(p.name() + ":" + (p is P));'
    files = {
        "P.as": "package {\npublic interface P {\nfunction name():String;\n}\n}\n",
        "Q.as": "package {\npublic class Q implements P {\n"
        'public function name():String { return "q"; }\n}\n}\n',
    }
    return (body, files)


def v_namespaces(rng):
    if rng.randrange(2) == 0:
        body = "use namespace nsA;\nvar h:NSHelp = new NSHelp();\ntrace(h.getV());"
    else:
        body = "var h:NSHelp = new NSHelp();\ntrace(h.nsA::getV());"
    files = {
        "nsA.as": "package {\npublic namespace nsA;\n}\n",
        "NSHelp.as": "package {\npublic class NSHelp {\n"
        "nsA function getV():int { return 42; }\n}\n}\n",
    }
    return (body, files)


def v_vector(rng):
    w = pick(rng, ["int", "String", "Number", "uint"])
    lit = {"int": "3", "uint": "4", "Number": "1.5", "String": '"s"' % ()}[w]
    body = (
        "var v:Vector.<%s> = new Vector.<%s>();\nv.push(%s);\n"
        "var w:Vector.<Vector.<int>> = new Vector.<Vector.<int>>();\n"
        "w.push(new Vector.<int>());\ntrace(v.length + \":\" + w.length);"
        % (w, w, lit)
    )
    return (body, {})


def v_e4x(rng):
    style = cycle("v_e4x", 4)
    if style == 0:
        body = (
            'var x:XML = <a><b id="1">hi</b><b id="2">yo</b></a>;\n'
            "trace(x.b.length() + \":\" + x.b[0].@id + \":\" + x..b.length());"
        )
    elif style == 1:
        body = (
            'var x:XML = <a><b>3</b><b>7</b></a>;\n'
            "var f:XMLList = x.b.(text() == \"7\");\ntrace(f.length());"
        )
    elif style == 2:
        body = (
            "default xml namespace = \"http://e/x\";\n"
            'var x:XML = <a xmlns="http://e/x"><b>1</b></a>;\ntrace(x.b.length());'
        )
    else:
        body = (
            'var ns:Namespace = new Namespace("http://e/n");\n'
            'var x:XML = <a><n:b xmlns:n="http://e/n">v</n:b></a>;\n'
            "trace(x.ns::b.length());"
        )
    return (body, {})


def v_regex(rng):
    style = cycle("v_regex", 3)
    if style == 0:
        body = 'var re:RegExp = /ab+c/gi;\ntrace("xABCxx".replace(re, "Q"));'
    elif style == 1:
        body = (
            'var re:RegExp = new RegExp("a(b+)", "g");\n'
            'var m:Object = re.exec("xxabbby");\ntrace(m != null && m[1] == "bbb");'
        )
    else:
        body = 'var re:RegExp = /\\d+/;\ntrace(re.test("abc123"));'
    return (body, {})


def v_accessors(rng):
    body = "var o:Acc = new Acc();\no.val = 7;\ntrace(o.val + \":\" + Acc.count);"
    files = {
        "Acc.as": "package {\npublic class Acc {\nprivate var _v:int;\n"
        "public static var count:int = 0;\n"
        "public function get val():int { return _v; }\n"
        "public function set val(x:int):void { _v = x; count++; }\n}\n}\n",
    }
    return (body, files)


def v_modifiers(rng):
    body = "var d:D = new D();\nd.extra = 1;\ntrace(d.a() + d.fin() + D.S);"
    files = {
        "D.as": "package {\npublic dynamic class D {\n"
        'public static const S:String = "s";\n'
        'public final function fin():String { return "f"; }\n'
        'public function a():String { var f:Function = function():String { return "a"; }; return f(); }\n'
        "}\n}\n",
    }
    return (body, files)


def v_metadata(rng):
    tag = ["Bindable", 'RemoteClass(alias="x.Y")', 'MyMeta(k="v", n=3)'][cycle("v_metadata", 3)]
    body = "var m:M = new M();\ntrace(m.x);"
    files = {
        "M.as": "package {\n[%s]\npublic class M {\n[Bindable]\npublic var x:int = 1;\n}\n}\n"
        % tag,
    }
    return (body, files)


def v_include(rng):
    body = 'include "inc.as"\ntrace(INCV + ":" + incFn());'
    return ("INCLUDE", body)


def v_config(rng):
    pick_ = rng.randrange(3)
    if pick_ == 0:
        body = 'trace(CONFIG::DEBUG ? "dbg" : "rel");'
    elif pick_ == 1:
        body = 'CONFIG::DEBUG { trace("d"); }\nCONFIG::RELEASE { trace("r"); }'
    else:
        body = 'var s:String = CONFIG::NAME;\ntrace(s);'
    return ("CONFIG", body)


def v_labels(rng):
    body = (
        "var out:int = 0;\nouter: for (var i:int = 0; i < 5; i++) {\n"
        "inner: for (var j:int = 0; j < 5; j++) {\n"
        "if (j == 2) continue inner;\nif (i == 3) break outer;\nout++;\n}\n}\n"
        'trace(out);\nmyLab: trace("done");'
    )
    return (body, {})


def v_try(rng):
    style = cycle("v_try", 3)
    if style == 0:
        body = (
            "try {\nthrow new TypeError(\"t\");\n} catch (e:TypeError) {\n"
            'trace("te");\n} catch (e:Error) {\ntrace("e");\n} finally {\ntrace("fin");\n}'
        )
    elif style == 1:
        body = (
            "try {\ntry { throw 7; } finally { trace(\"in\"); }\n"
            "} catch (e:*) { trace(\"out:\" + e); }"
        )
    else:
        body = "try { throw new RangeError(\"r\"); } catch (e:RangeError) { trace(\"r\"); }"
    return (body, {})


def v_switch(rng):
    lit = pick(rng, ["a", "b", "c", "z"])
    num = rng.randrange(4)
    body = (
        "var s:String = \"%s\";\nvar r:int = 0;\nswitch (s) {\n"
        'case "a": r = 1; break;\ncase "b": case "c": r = 2; break;\n'
        "default: r = 9;\n}\n"
        "switch (%d) { case 1: r += 10; break; default: r += 100; }\ntrace(r);"
        % (lit, num)
    )
    return (body, {})


def v_loops(rng):
    body = (
        "var o:Object = {a:1, b:2};\nvar s:String = \"\";\n"
        "for (var k:String in o) { s += k; }\n"
        "for each (var v:int in o) { s += v; }\n"
        "var a:Array = [1, 2, 3];\nfor each (var x:int in a) { s += x; }\n"
        "for (var i:int = 0; i < 3; i++) { s += i; }\ntrace(s);"
    )
    return (body, {})


def v_closures(rng):
    body = (
        "var fns:Array = [];\nfor (var i:int = 0; i < 3; i++) {\n"
        "(function(n:int):void { fns.push(function():int { return n * 2; }); })(i);\n}\n"
        "var g:Function = function(a:int, ...rest:Array):int { var t:int = a; "
        "for each (var x:int in rest) t += x; return t; };\n"
        "trace(fns[1]() + \":\" + g(1, 2, 3) + \":\" + helpers.Util.run(g, [4, 5]));"
    )
    files = {
        "helpers/Util.as": "package helpers {\npublic class Util {\n"
        "public static function run(f:Function, a:Array):int { return f.apply(null, a); }\n"
        "}\n}\n",
    }
    return (body, files)


def v_coerce(rng):
    body = (
        'var o:Object = "123";\nvar i:int = int(o);\nvar n:Number = Number(o);\n'
        "var s:String = String(i);\nvar b:Boolean = Boolean(o);\n"
        "var sp:Sprite = this as Sprite;\n"
        'trace(i + ":" + n + ":" + s + ":" + b + ":" + (sp is Sprite));'
    )
    return (body, {})


def v_misc(rng):
    kind = cycle("v_misc", 5)
    if kind == 0:
        body = "var d:Date = new Date(2020, 1, 1);\n" 'trace(d.getFullYear() + ":" + Math.max(3, 4));'
    elif kind == 1:
        body = 'var s:String = " a b ";\ntrace(s.split(" ").length + ":" + parseFloat("1.5"));'
    elif kind == 2:
        body = "with (this) { trace(x + \":\" + y); }"
    elif kind == 3:
        body = "var t:* = undefined;\ntrace(t === undefined);"
    else:
        body = 'trace(delete this["qq"]);'
    return (body, {})


BUILDERS = [
    "classes", "interfaces", "namespaces", "vector", "e4x", "regex",
    "accessors", "modifiers", "metadata", "include", "config", "labels",
    "try", "switch", "loops", "closures", "coerce", "misc",
]

FN = {
    "classes": v_classes, "interfaces": v_interfaces, "namespaces": v_namespaces,
    "vector": v_vector, "e4x": v_e4x, "regex": v_regex, "accessors": v_accessors,
    "modifiers": v_modifiers, "metadata": v_metadata, "include": v_include,
    "config": v_config, "labels": v_labels, "try": v_try, "switch": v_switch,
    "loops": v_loops, "closures": v_closures, "coerce": v_coerce, "misc": v_misc,
}
