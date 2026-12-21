//! Round-trip property over a snippet corpus covering every
//! construct, plus generated arithmetic expressions.

use crate::as3::support::assert_roundtrip;

const SNIPPETS: &[&str] = &[
    "",
    "var x:int = 1;",
    "package p { import a.B; public class C extends D implements E { public var f:int = 0; } }",
    "package p { public interface I { function m(a:int, ...r):String; } }",
    "function f(a:int = 1, b:String = \"s\"):void { if (a > 0) { return; } else if (a < 0) { throw new Error(); } }",
    "var x = [1, 2, [3, 4], {k: v}];",
    "var x = a.b.c.d(e.f, g[0], h.i());",
    "switch (x) { case 1: a(); break; case 2: case 3: b(); default: c(); }",
    "try { a(); } catch (e:Error) { b(e); } catch (e2) { c(); } finally { d(); }",
    "for (var i:int = 0; i < n; i++) { total += i * i; }",
    "for each (var item:String in items) { trace(item); }",
    "while (x) { if (y) break; else continue; }",
    "do { x--; } while (x > 0);",
    "label: while (x) { break label; }",
    "var s = \"double\"; var t = 'single'; var u = \"esc\\nape\";",
    "var r = /a+b/gi; var n = 0xDEADbeef; var m = .5e-3;",
    "var x = <root a=\"1\" b={v}><child>body {expr} tail</child><!-- c --><![CDATA[raw]]></root>;",
    "var x = <>one<two/>three</>;",
    "namespace uri = \"http://example.com\"; use namespace uri;",
    "var x = ns::thing; var y = obj.@attr; var z = obj..desc;",
    "const MAX:int = 100;",
    "package p { class C { static const NAME:String = \"n\"; } }",
    "class C { private static var cache:Object = {}; public function C() { super(); } }",
    "var f = function(a:int, b:int):int { return a + b; };",
    "a = b ? c : d; e = f || g && h; i = -j + ~k;",
    "var x = (a + b) * c - d / (e % f);",
    "include \"chunk.as\"; default xml namespace = ns;",
    "package p { [Bindable] public class C { [Inspectable(category=\"General\", defaultValue=maybe)] public var level:int; } }",
    "var x = new Vector.<flash.display.Sprite>();",
    "x = a instanceof Array; y = b is String; z = c as Number;",
    "delete obj.prop; void 0; typeof obj;",
    "var o = {unquoted: 1, \"quoted key\": 2, 42: 3};",
    "super(a, b); this.method();",
    "if (a) { f(); } else if (b) { g(); } else { h(); }",
    "with (doc) { trace(title); }",
    ";\n;\n",
    "function f():void { var local:int; local = 1; }",
];

#[test]
fn snippet_corpus_round_trips() {
    let mut failures = Vec::new();
    for src in SNIPPETS {
        if let Err(report) =
            crate::as3::support::check(src, &ash_print::as3::PrintOptions::default())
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

    use crate::as3::support::assert_roundtrip;

    fn atom() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("a".to_string()),
            Just("b".to_string()),
            Just("42".to_string()),
            Just("x.y".to_string()),
            Just("\"s\"".to_string()),
            Just("null".to_string()),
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
            assert_roundtrip(&format!("function f():void {{ var x = {e}; }}"));
        }
    }
}
