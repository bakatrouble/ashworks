//! Expression printing: canonical literals, operators and the
//! parser's precedence rotation, calls/members/new, legacy
//! get/set, ternary, typeof/delete/void, unary forms.

use crate::as2::support::{assert_prints, assert_roundtrip};

#[test]
fn literals_print_canonically() {
    assert_prints("var a = 1;", "var a = 1;\n");
    assert_prints("var a = 0xFF;", "var a = 0xFF;\n");
    assert_prints("var a = 010;", "var a = 010;\n");
    assert_prints("var a = true;", "var a = true;\n");
    assert_prints("var a = false;", "var a = false;\n");
    assert_prints("var a = null;", "var a = null;\n");
    assert_prints("var a = undefined;", "var a = undefined;\n");
    assert_prints("var a = 'x';", "var a = \"x\";\n");
    // Raw numeric spellings survive verbatim.
    for src in [
        "var a = 2147483647;",
        "var a = 2147483648;",
        "var a = 0.0;",
        "var a = 1.23;",
        "var a = .5;",
        "var a = 5.;",
        "var a = 1e10;",
        "var a = 1E-10;",
        "var a = 2.5e+3;",
        "var a = .5e2;",
        "var a = 5.e3;",
        "var a = 0x1A2b;",
    ] {
        assert_roundtrip(src);
        assert_prints(src, &format!("{};\n", src.trim_end_matches(';')));
    }
}

#[test]
fn string_escapes_round_trip() {
    // The AS2 decoder only decodes \n \r \t \\ \" \'; any other
    // escape keeps its backslash, so canonical quoting must not
    // emit \b/\f/\v/\uXXXX for control characters.
    for src in [
        r#"var s = "tab\there";"#,
        r#"var s = "new\nline";"#,
        r#"var s = "quote\"here";"#,
        r"var s = 'single\'quote';",
        r#"var s = "back\\slash";"#,
        r#"var s = "kept\bescape";"#,
        r#"var s = "kept\uxxxx";"#,
        "var s = \"raw\u{8}control\";",
        "var s = 'has \"double\" quotes';",
        r#"var s = "\"/* not a comment */\"";"#,
    ] {
        assert_roundtrip(src);
    }
    assert_prints(r"var s = 'single\'quote';", "var s = \"single'quote\";\n");
    assert_prints(
        r#"var s = "kept\bescape";"#,
        "var s = \"kept\\\\bescape\";\n",
    );
}

#[test]
fn operators_and_precedence() {
    for src in [
        "var x = a + b - c * d / e % f;",
        "var x = a * b + c;",
        "var x = a + b * c;",
        "var x = a - b - c;",
        "var x = a / b / c;",
        "var x = a << b + 1;",
        "var x = a + b << c;",
        "var x = a < b == c > d;",
        "var x = a == b != c === d !== e;",
        "var x = a & b | c ^ d;",
        "var x = a & b == c;",
        "var x = a && b || c;",
        "var x = a || b && c;",
        "var x = a && b && c;",
        "var x = a instanceof b;",
        "var x = a eq b;",
        "var x = a gt b;",
        "var x = a ge b;",
        "var x = a lt b;",
        "var x = a le b;",
        "var x = a ne b;",
        "var x = a and b;",
        "var x = a or b;",
        "var x = a eq b == c;",
        "var x = -a + b;",
        "var x = a + -b;",
        "var x = !a && ~b;",
        "var x = typeof a.b + 1;",
        "var x = (typeof a.b == \"number\") ? 1 : 2;",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = a+b*c;", "var x = a + b * c;\n");
    assert_prints("var x = a*(b+c);", "var x = a * (b + c);\n");
    assert_prints("var x = not a;", "var x = !a;\n");
    assert_prints("var x = a eq b;", "var x = a eq b;\n");
    assert_prints("var x = a  instanceof  b;", "var x = a instanceof b;\n");
}

#[test]
fn assignments() {
    for src in [
        "a = 1;",
        "a += 1;",
        "a -= 1;",
        "a *= 1;",
        "a /= 1;",
        "a %= 1;",
        "a &= 1;",
        "a |= 1;",
        "a ^= 1;",
        "a <<= 1;",
        "a >>= 1;",
        "a >>>= 1;",
        "a = b = 1;",
        "a += b += 1;",
        "obj.prop = obj.other += 1;",
        "arr[0] = 1;",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("a++;\n", "a++;\n");
    assert_prints("a+=1;", "a += 1;\n");
}

#[test]
fn calls_members_and_new() {
    for src in [
        "var x = a.b.c.d;",
        "var x = a[0];",
        "var x = a[b];",
        "var x = a[\"b\"];",
        "var x = a[\"foo bar\"];",
        "var x = a[\"class\"];",
        "var x = f(1, 2);",
        "var x = a.b(1).c[2](3);",
        "var x = new Array();",
        "var x = new Array;",
        "var x = new a.b.C(1, 2);",
        "var x = new Object().toString();",
        "var x = (function() { return 1; })();",
        "var x = f()();",
        "trace(\"hi\");",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = a . b . c;", "var x = a.b.c;\n");
    assert_prints("var x = a[\"b\"];", "var x = a.b;\n");
    assert_prints("var x = a[\"foo bar\"];", "var x = a[\"foo bar\"];\n");
    assert_prints("var x = new Array;", "var x = new Array();\n");
    assert_prints("f( 1,2 );", "f(1, 2);\n");
}

#[test]
fn legacy_get_set() {
    assert_prints("var y = get(x);", "var y = get(x);\n");
    assert_prints("set(x, 15);", "set(x, 15);\n");
    assert_roundtrip("var y = get(\"x\");");
    assert_roundtrip("set(a.b, get(c));");
    assert_roundtrip("var y = get(x).length;");
}

#[test]
fn ternary_and_parens() {
    for src in [
        "var x = a ? b : c;",
        "var x = a ? b ? c : d : e;",
        "var x = a ? b : c ? d : e;",
        "var x = a + b ? c : d;",
        "var x = a ? b : c + d;",
        "var x = (a);",
        "var x = ((a + b));",
        "var x = (a + b) * (c - d);",
        "f((a));",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = (a);", "var x = (a);\n");
    assert_prints("var x = ((a + b));", "var x = ((a + b));\n");
}

#[test]
fn typeof_delete_void() {
    for src in [
        "var x = typeof a;",
        "var x = typeof a.b;",
        "var x = typeof a.b();",
        "var x = typeof a.b + 1;",
        "var x = delete a.b;",
        "var x = delete a.b + 1;",
        "var x = void 0;",
        "var x = typeof (a + b);",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = typeof a.b;", "var x = typeof a.b;\n");
    assert_prints("var x = void 0;", "var x = void 0;\n");
}

#[test]
fn unary_forms() {
    for src in [
        "var x = -a;",
        "var x = +a;",
        "var x = ~a;",
        "var x = !a;",
        "var x = ++a;",
        "var x = --a;",
        "var x = a++;",
        "var x = a--;",
        "var x = - -a;",
        "var x = !!a;",
        "var x = -123;",
        "var x = -0xFF;",
        "var x = -(a + b);",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = - -a;", "var x = - -a;\n");
    assert_prints("var x = a++ + ++b;", "var x = a++ + ++b;\n");
}

#[test]
fn array_object_literals() {
    assert_prints("var a = [1,2,3];", "var a = [1, 2, 3];\n");
    assert_prints("var a = [];", "var a = [];\n");
    assert_prints("var o = {a:1};", "var o = {a: 1};\n");
    assert_prints("var o = {};", "var o = {};\n");
    for src in [
        "var a = [1, [2, [3]], {x: []}];",
        "var o = {a: 1, b: o2, fn: function() { return 1; }};",
        "var o = {num: 1, trace: trace};",
        "var a = new Array(1, 2, {});",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn function_literals() {
    assert_prints(
        "var f = function(a) { return a; };",
        "var f = function(a) {\n    return a;\n};\n",
    );
    assert_roundtrip("var f = function():Void { g(function():Void {}); };");
    assert_roundtrip("var f = function named(a:Number):Number { return a; };");
    assert_roundtrip("call(function() { trace(1); });");
}
