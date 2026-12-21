//! Expression printing and round-trips.

use crate::as3::support::{assert_prints, assert_roundtrip};

#[test]
fn literals_print_canonically() {
    assert_prints("var a = 1;", "var a = 1;\n");
    assert_prints("var a = 0xFF;", "var a = 0xFF;\n");
    assert_prints("var a = true;", "var a = true;\n");
    assert_prints("var a = null;", "var a = null;\n");
    assert_prints("var a = /ab+c/gi;", "var a = /ab+c/gi;\n");
    // Any quote style becomes double quotes with canonical escapes.
    assert_prints("var a = 'x';", "var a = \"x\";\n");
    assert_prints(
        r#"var a = 'it\'s "fine" \\ ok'; "#,
        "var a = \"it's \\\"fine\\\" \\\\ ok\";\n",
    );
}

#[test]
fn string_escapes_round_trip() {
    for src in [
        r#"var a = "tab\tnewline\ncarriage\r";"#,
        r#"var a = "bellformvtabback";"#,
        r#"var a = "unicodeéA";"#,
        "var a = \"mix'ed \\\"quotes\\\"\";",
        "var a = '';",
        r#"var a = "\x41Bé";"#,
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn operators_and_precedence() {
    for src in [
        "var x = a + b * c - d / e % f;",
        "var x = a * (b + c);",
        "var x = (a + b) * c;",
        "var x = a && b || c && d;",
        "var x = a == b && c !== d || e >= f;",
        "var x = a << 2 >> 1 >>> 3;",
        "var x = a | b ^ c & d;",
        "var x = !a && ~b;",
        "var x = -a + +b;",
        "var x = - -a;",
        "var x = a - -b;",
        "var x = a + ++b;",
        "var x = a++ + b;",
        "var x = typeof a;",
        "var x = typeof a.b;",
        "var x = delete a.b;",
        "var x = void 0;",
        "var x = void;",
        "var x = a ? b : c;",
        "var x = a ? b ? c : d : e;",
        "var x = a in b;",
        "var x = a is String;",
        "var x = a as String;",
        "var x = a instanceof b.C;",
        "var x = (a, b);",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = a+b*c;", "var x = a + b * c;\n");
    assert_prints("var x = a*(b+c);", "var x = a * (b + c);\n");
}

#[test]
fn assignments() {
    for src in [
        "a = b;",
        "a += b;",
        "a -= b;",
        "a *= b;",
        "a /= b;",
        "a %= b;",
        "a &= b;",
        "a |= b;",
        "a ^= b;",
        "a <<= b;",
        "a >>= b;",
        "a >>>= b;",
        "a = b = c;",
        "a.b[0].c = d;",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn calls_members_and_new() {
    for src in [
        "f();",
        "f(a, b + c, d.e);",
        "a.b.c(1).d[2];",
        "a[0][1];",
        "a.b[0].c;",
        "this.f();",
        "var x = new Date();",
        "var x = new Date;",
        "var x = new a.b.C(1, 2);",
        "var x = new Vector.<int>([1, 2]);",
        "var x = new Vector.<Vector.<String>>();",
        "var x = new <int>[1, 2, 3];",
        "var x = new Date().getTime();",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn member_selector_forms() {
    for src in [
        "var x = a.ns::b;",
        "var x = a.@b;",
        "var x = ns::b;",
        "var x = @b;",
        "var x = ns::*;",
        "var x = a..b;",
        "var x = a..ns::b;",
        "var x = xml.@id;",
        "var x = xml.ns::attr;",
        "var x = a.(b);",
        "var x = (ns)::b;",
        "var x = a.*; ",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x = a.ns::b;", "var x = a.ns::b;\n");
}

#[test]
fn array_object_vector_literals() {
    assert_prints("var a = [1,2,3];", "var a = [1, 2, 3];\n");
    assert_prints("var a = [];", "var a = [];\n");
    assert_prints("var o = {a:1};", "var o = {a: 1};\n");
    assert_prints("var o = {};", "var o = {};\n");
    for src in [
        "var a = [1,,3];",
        "var o = {a: 1, \"b\": 2, 3: 4, 'c': 5};",
        "var o = {nested: {deep: [1, {x: 2}]}};",
        "var v = new <String>[\"a\", \"b\"];",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn function_literals() {
    assert_prints(
        "var f = function(x:int):void { return; };",
        "var f = function(x: int): void {\n    return;\n};\n",
    );
    assert_roundtrip("var f = function():void { g(function():void {}); };");
}

#[test]
fn xml_literals() {
    assert_prints(
        "var x = <a href=\"u\">text</a>;",
        "var x = <a href=\"u\">text</a>;\n",
    );
    for src in [
        "var x = <a>plain</a>;",
        "var x = <a b=\"1\" c='2'>t</a>;",
        "var x = <a/>;",
        "var x = <a></a>;",
        "var x = <a>content</>;",
        "var x = <>list {v} items</>;",
        "var x = <a>{v} and {w}</a>;",
        "var x = <a b={v}>t</a>;",
        "var x = <a b={v} c=\"w\">t {x} u</a>;",
        "var x = <a b=\"{v}\">t</a>;",
        "var x = <a>&lt;tag&gt; &amp; more</a>;",
        "var x = <a>&#123;hi&#125; &#65;</a>;",
        "var x = <a><![CDATA[raw <>&]]></a>;",
        "var x = <a><!-- note --></a>;",
        "var x = <a><?pit data?></a>;",
        "var x = <![CDATA[top]]>;",
        "var x = <a><b>inner</b> tail</a>;",
        "var x = <a attr=\"a &amp; b\">t</a>;",
        "var x = <a>show &lt;b&gt;bold&lt;/b&gt; end</a>;",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn paren_nodes_are_preserved() {
    assert_prints("var x = (a);", "var x = (a);\n");
    assert_prints("var x = ((a + b));", "var x = ((a + b));\n");
    assert_roundtrip("var x = (a + b) * (c - d);");
    assert_roundtrip("f((a));");
}
