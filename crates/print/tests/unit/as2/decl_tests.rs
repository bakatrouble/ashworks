//! Declaration printing: variables, functions and signatures,
//! classes/interfaces with member attributes.

use crate::as2::support::{assert_prints, assert_roundtrip};

#[test]
fn variables() {
    assert_prints("var x:int=1;", "var x: int = 1;\n");
    assert_prints("var x;", "var x;\n");
    assert_prints(
        "var x:Number = 42, y = \"s\";",
        "var x: Number = 42, y = \"s\";\n",
    );
    assert_prints("var x:void;", "var x: Void;\n");
    assert_roundtrip("var a, b, c;");
    assert_roundtrip("var o:Object = {}; var arr:Array = [];");
    assert_roundtrip("function f() { var local:Number; local = 1; }");
}

#[test]
fn functions() {
    assert_prints(
        "function add(a:Number, b:Number):Number { return a + b; }",
        "function add(a: Number, b: Number): Number {\n    return a + b;\n}\n",
    );
    assert_prints("function f():void {}", "function f(): Void {\n}\n");
    assert_prints("function f() {}", "function f() {\n}\n");
    assert_roundtrip("function get size():Number { return 1; }");
    assert_roundtrip("function set size(v:Number) { trace(v); }");
    assert_roundtrip("function f(a, b:String, c) { trace(a); }");
    assert_roundtrip("function outer() { function inner() { return 1; } return inner(); }");
    assert_roundtrip("var m = obj.method;");
}

#[test]
fn classes() {
    assert_prints("class C {}", "class C {\n}\n");
    assert_prints("dynamic class C {}", "class C {\n}\n");
    assert_prints(
        "class path.to.C extends path.to.B implements path.to.I, Other { }",
        "class path.to.C extends path.to.B implements path.to.I, Other {\n}\n",
    );
    assert_prints(
        "class C { var x = 5; static var y; public function m() { trace(x); } }",
        "class C {\n    var x = 5;\n    static var y;\n    public function m() {\n        trace(x);\n    }\n}\n",
    );
    // Attribute words print in canonical order regardless of
    // source order: visibility, static, intrinsic.
    assert_prints(
        "class C { static public function m() { } }",
        "class C {\n    public static function m()\n}\n",
    );
    assert_prints(
        "class C { private function secret() {} static function main() { trace(1); } }",
        "class C {\n    private function secret()\n    static function main() {\n        trace(1);\n    }\n}\n",
    );
    assert_roundtrip("intrinsic class C { intrinsic function m(); }");
    assert_roundtrip("class C { function get p() { return 1; } function set p(v) { trace(v); } }");
    assert_roundtrip("class C { var BitmapData = \"x\"; function C() { trace(BitmapData); } }");
}

#[test]
fn interfaces() {
    assert_prints("interface I {}", "interface I {\n}\n");
    assert_prints(
        "interface I extends J { function m(a:Number):String; function n(); }",
        "interface I extends J {\n    function m(a: Number): String;\n    function n();\n}\n",
    );
    assert_roundtrip("interface path.to.I { function success(); }");
}
