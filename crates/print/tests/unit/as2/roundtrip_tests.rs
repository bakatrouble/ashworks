//! Round-trip property over a snippet corpus covering every
//! AS2 construct, plus generated arithmetic expressions.

use crate::as2::support::assert_roundtrip;

const SNIPPETS: &[&str] = &[
    "",
    "var x:Number = 1;",
    "import flash.display.BitmapData;",
    "class C extends D implements E, F { public static var f:Number = 0; function get g():Number { return f; } }",
    "interface I extends J { function m(a:Number, b):String; }",
    "function add(a:Number, b:Number):Number { if (a > 0) { return a; } else if (a < 0) { throw \"neg\"; } return b; }",
    "var x = [1, 2, [3, 4], {k: v}];",
    "var x = a.b.c.d(e.f, g[0], h.i());",
    "var x = new Array(1, 2); var y = new Object;",
    "switch (x) { case 1: a(); break; case 2: case 3: b(); default: c(); }",
    "try { a(); } catch (e:Error) { b(e); } catch (e2) { c(); } finally { d(); }",
    "for (var i:Number = 0; i < n; i++) { total += i * i; }",
    "for (k in obj) { trace(k); }",
    "for (;;) { if (x) break; }",
    "while (x) { if (y) break; else continue; }",
    "do { x--; } while (x > 0);",
    "loop1: while (x) { break loop1; }",
    "var s = \"double\"; var t = 'single'; var u = \"esc\\nape\";",
    "var r = 0xDEADbeef; var m = .5e-3; var n = 2147483648;",
    "var x = a eq b; var y = a and b; var z = not a;",
    "function get size():Number { return 1; }",
    "class C { private static var cache:Object = {}; public function C() { trace(1); } }",
    "var f = function(a:Number):Number { return a + 1; };",
    "a = b ? c : d; e = f || g && h; i = -j + ~k;",
    "var x = (a + b) * c - d / (e % f);",
    "#include \"chunk.as\"",
    "if (a) { f(); } else if (b) { g(); } else { h(); }",
    "with (doc) { trace(title); }",
    "tellTarget (x) { trace(1); }",
    "ifFrameLoaded (\"scene\", 2) { trace(1); }",
    "on (press) { trace(1); }",
    "var y = get(x); set(x, 2);",
    "var t = typeof obj.prop; var d = delete obj.prop; var v = void 0;",
    "trace(a instanceof Array);",
    "superCallTarget.method();",
    "dynamic class D { }",
    "intrinsic class I { intrinsic function m(); }",
    "function f():Void { var local:Number; local = 1; }",
    "var o = {unquoted: 1, other: call()};",
    "while (x) x++; trace(\"done\");",
];

#[test]
fn snippet_corpus_round_trips() {
    let mut failures = Vec::new();
    for src in SNIPPETS {
        if let Err(report) =
            crate::as2::support::check(src, &ash_print::as2::PrintOptions::default())
        {
            failures.push(format!("--- {src}\n{report}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} snippets failed round-trip/idempotence:\n{}",
        failures.len(),
        SNIPPETS.len(),
        failures.join("\n")
    );
}

#[test]
fn snippet_corpus_individual_cases() {
    for src in SNIPPETS {
        assert_roundtrip(src);
    }
}

mod generated {
    use proptest::prelude::*;

    use crate::as2::support::assert_roundtrip;

    fn atom() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("a".to_string()),
            Just("b".to_string()),
            Just("42".to_string()),
            Just("x.y".to_string()),
            Just("\"s\"".to_string()),
            Just("null".to_string()),
            Just("a++".to_string()),
        ]
    }

    fn expr(depth: u32) -> impl Strategy<Value = String> {
        if depth == 0 {
            return atom().boxed();
        }
        prop_oneof![
            atom(),
            (expr(depth - 1), expr(depth - 1)).prop_map(|(l, r)| format!("({l} + {r})")),
            (expr(depth - 1), expr(depth - 1)).prop_map(|(l, r)| format!("{l} * {r}")),
            (expr(depth - 1), expr(depth - 1)).prop_map(|(l, r)| format!("{l} == {r}")),
            (expr(depth - 1), expr(depth - 1)).prop_map(|(l, r)| format!("{l} && {r}")),
            (expr(depth - 1), expr(depth - 1)).prop_map(|(l, r)| format!("{l} eq {r}")),
            expr(depth - 1).prop_map(|e| format!("-({e})")),
            expr(depth - 1).prop_map(|e| format!("!{e}")),
            (expr(depth - 1), expr(depth - 1)).prop_map(|(c, a)| format!("{c} ? {a} : b")),
            (expr(depth - 1), expr(depth - 1), expr(depth - 1))
                .prop_map(|(f, a, b)| format!("{f}({a}, {b})")),
            (atom(), expr(depth - 1)).prop_map(|(l, r)| format!("{l} = {r}")),
        ]
        .boxed()
    }

    proptest! {
        #[test]
        fn generated_expressions_round_trip(e in expr(3)) {
            assert_roundtrip(&format!("var x = {e};"));
            assert_roundtrip(&format!("function f():Void {{ var x = {e}; }}"));
        }
    }
}
