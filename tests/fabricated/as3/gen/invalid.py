"""Invalid AS3 cases, each aiming at one diagnostic. Builders return (body, files)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations


def e_type_mismatch(n):
    return ('var i:int = "nope%d";\ntrace(i);' % n, {})


def e_arg_count(n):
    body = "var r:int = Arity%d.two(1);\ntrace(r);" % n
    files = {
        "Arity%d.as" % n: "package {\npublic class Arity%d {\n"
        "public static function two(a:int, b:int):int { return a + b; }\n}\n}\n" % n,
    }
    return (body, files)


def e_undefined_var(n):
    return ("var x:int = noSuchVar%d;\ntrace(x);" % n, {})


def e_undefined_class(n):
    return ("var v:NoSuchClass%d = new NoSuchClass%d();\ntrace(v);" % (n, n), {})


def e_undefined_pkg(n):
    return ("import no.such%d.Foo;\ntrace(1);" % n, {})


def e_dup_var(n):
    return ("var d:int = 1;\nvar d:int = 2;\ntrace(d);", {})


def e_dup_method(n):
    body = "var d:Dup%d = new Dup%d();\ntrace(d);" % (n, n)
    files = {
        "Dup%d.as" % n: "package {\npublic class Dup%d {\n"
        "public function m():void {}\npublic function m():void {}\n}\n}\n" % n,
    }
    return (body, files)


def e_private_access(n):
    body = "var p:Priv%d = new Priv%d();\nvar x:int = p.s;\ntrace(x);" % (n, n)
    files = {
        "Priv%d.as" % n: "package {\npublic class Priv%d {\nprivate var s:int = 1;\n}\n}\n" % n,
    }
    return (body, files)


def e_override_missing(n):
    body = "var s:Sub%d = new Sub%d();\ntrace(s);" % (n, n)
    files = {
        "Base%d.as" % n: "package {\npublic class Base%d {\n"
        "public function f():void {}\n}\n}\n" % n,
        "Sub%d.as" % n: "package {\npublic class Sub%d extends Base%d {\n"
        "override public function g():void {}\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_override_sig(n):
    body = "var s:S%d = new S%d();\ntrace(s);" % (n, n)
    files = {
        "B%d.as" % n: "package {\npublic class B%d {\n"
        "public function f(a:int):void {}\n}\n}\n" % n,
        "S%d.as" % n: "package {\npublic class S%d extends B%d {\n"
        "override public function f(a:String):void {}\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_iface_missing(n):
    body = "var c:C%d = new C%d();\ntrace(c);" % (n, n)
    files = {
        "I%d.as" % n: "package {\npublic interface I%d {\n"
        "function a():void;\nfunction b():void;\n}\n}\n" % n,
        "C%d.as" % n: "package {\npublic class C%d implements I%d {\n"
        "public function a():void {}\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_syntax_brace(n):
    return ("SYNTAX_BRACE", {})


def e_syntax_stray(n):
    return ("SYNTAX_STRAY", {})


def e_final_override(n):
    body = "var g:G%d = new G%d();\ntrace(g);" % (n, n)
    files = {
        "F%d.as" % n: "package {\npublic class F%d {\n"
        "public final function f():void {}\n}\n}\n" % n,
        "G%d.as" % n: "package {\npublic class G%d extends F%d {\n"
        "override public function f():void {}\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_static_override(n):
    body = "var k:K%d = new K%d();\ntrace(k);" % (n, n)
    files = {
        "H%d.as" % n: "package {\npublic class H%d {\n"
        "public static function f():void {}\n}\n}\n" % n,
        "K%d.as" % n: "package {\npublic class K%d extends H%d {\n"
        "override public function f():void {}\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_const_assign(n):
    return ("const K:int = 1;\nK = 2;\ntrace(K);", {})


def e_bad_metadata(n):
    return ("[123]\ntrace(1);", {})


def e_bad_use_ns(n):
    return ("use namespace noSuchNs;\ntrace(1);", {})


def e_e4x_bad(n):
    return ('var x:XML = <a><b></a>;\ntrace(x);', {})


def e_regex_bad(n):
    return ("var re:RegExp = /abc;\ntrace(re);", {})


def e_include_missing(n):
    return ('include "nope-missing-%d.as"\ntrace(1);' % n, {})


def e_dup_param(n):
    return ("function dup%d(a:int, a:int):int { return a; }\ntrace(dup%d(1, 2));" % (n, n), {})


def e_noreturn(n):
    return ("var r:int = NoRet%d.noRet%d();\ntrace(r);" % (n, n),
            {"NoRet%d.as" % n: "package {\npublic class NoRet%d {\n"
             "public static function noRet%d():int { var x:int = 1; }\n}\n}\n" % (n, n)})


def e_breakout(n):
    if n % 2 == 0:
        return ("trace(1);\nbreak;", {})
    return ("trace(1);\ncontinue;", {})


def e_retvoid(n):
    return ("RetV%d.go();\ntrace(\"done\");" % n,
            {"RetV%d.as" % n: "package {\npublic class RetV%d {\n"
             "public static function go():void { return 1; }\n}\n}\n" % n})


def e_trynaked(n):
    return ("try {\ntrace(1);\n}\ntrace(2);", {})


def e_getsetmm(n):
    body = "var g:GS%d = new GS%d();\ng.v = \"s\";\ntrace(g.v);" % (n, n)
    files = {
        "GS%d.as" % n: "package {\npublic class GS%d {\nprivate var _v:int = 0;\n"
        "public function get v():int { return _v; }\n"
        "public function set v(x:String):void { _v = int(x); }\n}\n}\n" % n,
    }
    return (body, files)


def e_circular(n):
    body = "var a:CA%d = new CA%d();\ntrace(a);" % (n, n)
    files = {
        "CA%d.as" % n: "package {\npublic class CA%d extends CB%d {\n}\n}\n" % (n, n),
        "CB%d.as" % n: "package {\npublic class CB%d extends CA%d {\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_finalclass(n):
    body = "var f:FC%d = new FC%d();\ntrace(f);" % (n, n)
    files = {
        "F1%d.as" % n: "package {\npublic final class F1%d {\n}\n}\n" % n,
        "FC%d.as" % n: "package {\npublic class FC%d extends F1%d {\n}\n}\n" % (n, n),
    }
    return (body, files)


def e_newiface(n):
    body = "var s:NI%d = new NI%d();\ntrace(s);" % (n, n)
    files = {
        "NI%d.as" % n: "package {\npublic interface NI%d {\nfunction f():void;\n}\n}\n" % n,
    }
    return (body, files)


def e_callundef(n):
    body = "var s:String = \"x\";\ns.nope%d();\ntrace(s);" % n
    return (body, {})


BUILDERS3 = [
    ("noreturn", e_noreturn), ("breakout", e_breakout), ("retvoid", e_retvoid),
    ("trynaked", e_trynaked), ("getsetmm", e_getsetmm), ("circular", e_circular),
    ("finalclass", e_finalclass), ("newiface", e_newiface),
    ("callundef", e_callundef),
]


def e_config_undef(n):
    return ('var c:String = CONFIG::NOPE%d;\ntrace(c);' % n, {})


def e_const_nonconst(n):
    return ("const K:String = void 0;\ntrace(K);", {})


BUILDERS2 = [
    ("include-missing", e_include_missing), ("dup-param", e_dup_param),
    ("config-undef", e_config_undef), ("const-nonconst", e_const_nonconst),
]


BUILDERS = [
    ("type-mismatch", e_type_mismatch), ("arg-count", e_arg_count),
    ("undef-var", e_undefined_var), ("undef-class", e_undefined_class),
    ("undef-pkg", e_undefined_pkg), ("dup-var", e_dup_var),
    ("dup-method", e_dup_method), ("private-access", e_private_access),
    ("override-missing", e_override_missing), ("override-sig", e_override_sig),
    ("iface-missing", e_iface_missing), ("syntax-brace", e_syntax_brace),
    ("syntax-stray", e_syntax_stray), ("final-override", e_final_override),
    ("static-override", e_static_override), ("const-assign", e_const_assign),
    ("bad-metadata", e_bad_metadata), ("bad-use-ns", e_bad_use_ns),
    ("e4x-bad", e_e4x_bad), ("regex-bad", e_regex_bad),
]
