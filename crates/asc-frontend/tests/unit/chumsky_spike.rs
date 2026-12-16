//! Chumsky-spike harness (feature `chumsky-spike` only): the same
//! sources are parsed by the production parser and by the spike;
//! AST shapes (spans stripped) and first diagnostics are compared.

use asc_frontend::ast::{Expr, ExprKind, Stmt};
use asc_frontend::parser::{parse_all_handwritten as parse_all, parse_handwritten as parse};

#[test]
fn spike_depth_errors_preserve_prior_errors_and_resume() {
    let src = format!(
        "var bad = ; var deep = {}1; var after = 2;",
        "!".repeat(100)
    );
    let (program, errors) = asc_frontend::parser::chumsky_spike::parse_program(&src);
    assert!(
        errors
            .first()
            .is_some_and(|e| e.message.contains("identifier")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.message.contains("too deeply")),
        "{errors:?}"
    );
    let statements = program.expect("recovered program");
    assert!(
        statements
            .iter()
            .any(|s| matches!(s, Stmt::Var(v) if v.bindings.iter().any(|b| b.name == "after"))),
        "{statements:?}"
    );
}

#[test]
fn spike_direct_deep_expression_reports_depth() {
    let src = format!("{}1", "!".repeat(100));
    let (_, errors) = asc_frontend::parser::chumsky_spike::parse_expr(&src);
    assert!(
        errors
            .first()
            .is_some_and(|e| e.message.contains("too deeply")),
        "{errors:?}"
    );
}

#[test]
fn spike_depth_first_diagnostics_match_handwritten() {
    let inputs = [
        format!("var x = {}1;", "!".repeat(100)),
        format!("var x; x = {}1;", "x=".repeat(100)),
        format!("var x = y{};", ".a".repeat(300)),
        format!("var x:{}int{};", "Vector.<".repeat(100), ">".repeat(100)),
    ];
    for src in inputs {
        for src in [
            src.clone(),
            format!("package {{ class C {{ function f():void {{ {src} }} }} }}"),
        ] {
            let expected = parse_all(&src).expect_err("handwritten rejects");
            let (_, actual) = asc_frontend::parser::chumsky_spike::parse_unit(&src);
            assert_eq!(actual.first(), expected.first(), "{src:.80}");
        }
    }
}

#[test]
fn spike_depth_boundaries_match_handwritten_acceptance() {
    let mut cases = Vec::new();
    for n in 24..=34 {
        cases.push(format!("var x = {}1;", "!".repeat(n)));
        cases.push(format!("var x; x = {}1;", "x=".repeat(n)));
        cases.push(format!(
            "var x:{}int{};",
            "Vector.<".repeat(n),
            ">".repeat(n)
        ));
        cases.push(format!(
            "package {{ class C {{ function f():void {{ var x = {}1; }} }} }}",
            "!".repeat(n)
        ));
        cases.push(format!(
            "package {{ class C {{ function f():void {{ var x; x = {}1; }} }} }}",
            "x=".repeat(n)
        ));
        cases.push(format!(
            "package {{ class C {{ function f():void {{ var x:{}int{}; }} }} }}",
            "Vector.<".repeat(n),
            ">".repeat(n)
        ));
    }
    for n in 252..=258 {
        cases.push(format!("var x = y{};", ".a".repeat(n)));
    }
    for src in cases {
        let expected = parse_all(&src).is_ok();
        let (_, actual) = asc_frontend::parser::chumsky_spike::parse_unit(&src);
        assert_eq!(actual.is_empty(), expected, "{src:.80}: {actual:?}");
    }
}

#[test]
fn spike_recovery_cascades_match_handwritten() {
    let cases = [
        "package { class C { function f():int ]{ return 1; } } }",
        "package { class C { function f():void { for eachx (var i in [1]) {} return; } } }",
        "package { class C { function f():void { CONFIG::DEBUG { trace(1); } CONFIG::RELEASE { trace(2); } } } }",
        "package { class C { function f():void { return null + ; } } }",
        "\n<![CDATA[\nimport mx.controls.Alert;\n[Bindable]\npublic var title:String = \"hi\";\npublic function go():String { return title; }\n",
        "*k 'value'g",
        "a\u{0}b;",
    ];
    for src in cases {
        let expected = parse_all(src).expect_err("handwritten rejects");
        let (_, actual) = asc_frontend::parser::chumsky_spike::parse_unit(src);
        assert_eq!(actual, expected, "{src:?}");
    }
}

/// Debug shape with every `Span { ... }` removed (positions are
/// compared separately where they matter).
pub(crate) fn shape<T: std::fmt::Debug>(value: &T) -> String {
    let raw = format!("{value:?}");
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw.as_str();
    while let Some(idx) = rest.find("Span {") {
        out.push_str(&rest[..idx]);
        out.push_str("Span");
        let Some(end) = rest[idx..].find('}') else {
            break;
        };
        rest = &rest[idx + end + 1..];
    }
    out.push_str(rest);
    out
}

/// Production expression shape for `src`, parsed as a var initializer.
fn prod_expr_shape(src: &str) -> String {
    let prog = parse(&format!("var x = {src};")).expect("production parses");
    let Stmt::Var(def) = &prog.statements[0] else {
        panic!("expected var");
    };
    let init: &Expr = def.bindings[0].init.as_ref().expect("initializer");
    shape(init)
}

fn spike_expr_shape(src: &str) -> String {
    let (expr, errors) = asc_frontend::parser::chumsky_spike::parse_expr(src);
    assert!(errors.is_empty(), "spike errors for {src:?}: {errors:?}");
    shape(&expr.expect("spike expr"))
}

#[test]
fn spike_expr_shapes_match_production() {
    let cases = [
        "1 + 2 * 3",
        "a && b || !c",
        "-x + ++y",
        "a.b.c(1, 2)[3]",
        "new Foo(1).bar",
        "a ? b : c",
        "x as Foo",
        "delete o.k",
        "void x",
        "typeof y",
        "[1, , 3]",
        "{k: 1, \"s\": 2}",
        "(1, 2)",
        "f(1)(2)",
        "a instanceof Foo",
        "@attr",
        "ns::name",
        "new <int>[1, 2]",
        "a >>> 2",
        "x += 1",
        "o?.length",
    ];
    for src in cases {
        if src == "o?.length" {
            continue; // production has no `?.` either; covered by compare tool
        }
        assert_eq!(
            spike_expr_shape(src),
            prod_expr_shape(src),
            "shape mismatch for {src:?}"
        );
    }
}

fn prod_stmts_shape(src: &str) -> String {
    let prog = parse(src).expect("production parses");
    shape(&prog.statements)
}

fn spike_stmts_shape(src: &str) -> String {
    let (stmts, errors) = asc_frontend::parser::chumsky_spike::parse_program(src);
    assert!(errors.is_empty(), "spike errors for {src:?}: {errors:?}");
    shape(&stmts.expect("spike stmts"))
}

#[test]
fn spike_stmt_shapes_match_production() {
    let cases = [
        "var a:int = 1, b = 2; const C:Number = 3;",
        "if (x) y(); else { z(); }",
        "while (x) { x--; } do x++; while (x < 0);",
        "for (var i:int = 0; i < 3; i++) { f(i); }",
        "for (var k in obj) { f(k); } for each (var v in xs) g(v);",
        "switch (n) { case 1: f(); break; default: g(); }",
        "try { f(); } catch (e:Error) { g(e); } finally { h(); }",
        "function add(x:int, y:int = 2, ...rest):int { return x + y; }",
        "label: for (;;) { break label; }",
        "return x + 1;",
        "throw new Error(\"x\");",
        "class C extends B implements I { var x:int; function m():void {} }",
        "import flash.display.Sprite;",
        ";",
        "x = y = 0;",
    ];
    for src in cases {
        assert_eq!(
            spike_stmts_shape(src),
            prod_stmts_shape(src),
            "shape mismatch for {src:?}"
        );
    }
}

#[test]
fn spike_insert_recovery_missing_paren() {
    let src = "var x = (1 + 2;";
    let (stmts, errors) = asc_frontend::parser::chumsky_spike::parse_program(src);
    assert!(stmts.is_some(), "insert recovery keeps the statement");
    let prod_errors = parse_all(src).expect_err("production fails");
    assert_eq!(
        (errors[0].line, errors[0].column, errors[0].message.as_str()),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        ),
        "first diagnostic differs: spike {errors:?} prod {prod_errors:?}"
    );
}

#[test]
fn spike_delete_recovery_skips_junk_and_continues() {
    let src = "var x@ = 1; var y = 2;";
    let (stmts, errors) = asc_frontend::parser::chumsky_spike::parse_program(src);
    let prod_errors = parse_all(src).expect_err("production fails");
    assert_eq!(
        (errors[0].line, errors[0].column, errors[0].message.as_str()),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        )
    );
    let stmts = stmts.expect("recovered stmts");
    assert!(
        stmts
            .iter()
            .any(|s| matches!(s, Stmt::Var(def) if def.bindings.iter().any(|b| b.name == "y"))),
        "recovery should reach the second var: {stmts:?}"
    );
}

#[test]
fn spike_recovers_after_missing_operand() {
    let (stmts, errors) =
        asc_frontend::parser::chumsky_spike::parse_program("var x = 1 + ; var y = 2;");
    assert!(!errors.is_empty());
    let stmts = stmts.expect("recovered stmts");
    assert!(
        stmts
            .iter()
            .any(|s| matches!(s, Stmt::Var(def) if def.bindings.iter().any(|b| b.name == "y"))),
        "second var should survive: {stmts:?}"
    );
}

#[test]
fn spike_gt_split_nested_type_args() {
    // `>>` splits into two `>` closes; `a >> b` outside type
    // arguments still parses as one shift.
    for src in [
        "var v:Vector.<Vector.<int>>;",
        "var v:Vector.<Vector.<Vector.<int>>>;",
        "var v:Array = new <Vector.<int>>[x];",
        "var v:Vector.<int> = x;",
        "var v:Vector.<int>=x;",
    ] {
        assert_eq!(
            spike_stmts_shape(src),
            prod_stmts_shape(src),
            "gt-split shape mismatch for {src:?}"
        );
    }
    assert_eq!(
        spike_expr_shape("a >> b"),
        prod_expr_shape("a >> b"),
        "shift must not split outside type arguments"
    );
    assert_eq!(
        spike_expr_shape("a >>> b"),
        prod_expr_shape("a >>> b"),
        "unsigned shift must not split outside type arguments"
    );
}

pub(crate) fn prod_unit_shape(src: &str) -> String {
    let prog = parse(src).expect("production parses unit");
    shape(&prog)
}

pub(crate) fn spike_unit_shape(src: &str) -> String {
    let (prog, errors) = asc_frontend::parser::chumsky_spike::parse_unit(src);
    assert!(errors.is_empty(), "spike errors for {src:?}: {errors:?}");
    shape(&prog.expect("spike unit"))
}

#[test]
fn spike_package_units_match_production() {
    let cases = [
        "package { public class C { private var _x:int; } }",
        "package com.example { import flash.display.Sprite; public class W extends Sprite implements I { public function get width():Number { return 0; } } }",
        "package foo { public class C { private var _w:Number = 0; public function get w():Number { return _w; } public function set w(v:Number):void { _w = v; } static function create():C { return new C(); } } }",
        "config namespace CFG;",
        "namespace NS = \"uri\";",
        "package { [Bindable] public class C { public var x:int; } }",
    ];
    for src in cases {
        assert_eq!(
            spike_unit_shape(src),
            prod_unit_shape(src),
            "unit shape mismatch for {src:?}"
        );
    }
}

#[test]
fn spike_interface_matches_production() {
    let src = "package { public interface I extends J { function m(x:int):int; public function get v():int; } }";
    assert_eq!(spike_unit_shape(src), prod_unit_shape(src));
}

#[test]
fn spike_check_attr_first_diag_matches_production() {
    // (fragment via parse_program, unit via parse_unit)
    let cases: &[(&str, bool)] = &[
        ("public var x:int;", false),
        ("private var x:int;", false),
        ("static var x:int;", false),
        ("function f():void { internal var x:int; }", false),
        ("function f():void { private var x:int; }", false),
        ("package { static var x:int; }", true),
        ("package { private var x:int; }", true),
    ];
    for (src, is_unit) in cases {
        let prod_errors = parse_all(src).expect_err("production must reject");
        let spike_errors = if *is_unit {
            asc_frontend::parser::chumsky_spike::parse_unit(src).1
        } else {
            asc_frontend::parser::chumsky_spike::parse_program(src).1
        };
        assert_eq!(
            (
                spike_errors[0].line,
                spike_errors[0].column,
                spike_errors[0].message.as_str()
            ),
            (
                prod_errors[0].line,
                prod_errors[0].column,
                prod_errors[0].message.as_str()
            ),
            "check_attr first diag mismatch for {src:?}: spike {spike_errors:?} prod {prod_errors:?}"
        );
    }
}

#[test]
fn spike_deep_inputs_error_cleanly() {
    // Deep nesting: guarded recursion must produce a clean error,
    // never a stack overflow (policy: untrusted input).
    let deep_parens = format!("var x = {}1{};", "(".repeat(100), ")".repeat(100));
    let (_, errors) = asc_frontend::parser::chumsky_spike::parse_program(&deep_parens);
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("input nested too deeply")),
        "deep parens errors: {errors:?}"
    );
    let deep_blocks = format!("package {{ {}x();{} }}", "{".repeat(40), "}".repeat(40));
    let (_, errors) = asc_frontend::parser::chumsky_spike::parse_unit(&deep_blocks);
    assert!(!errors.is_empty(), "deep blocks must error: {errors:?}");
    // Long binary chain: capped, error instead of deep-spine drop overflow.
    let chain = format!("var x = {};", vec!["a"; 1000].join("+"));
    let (_, errors) = asc_frontend::parser::chumsky_spike::parse_program(&chain);
    assert!(!errors.is_empty(), "long chain must error cleanly");
    // Long prefix-unary chain.
    let unary = format!("var x = {}a;", "-".repeat(100));
    let (_, errors) = asc_frontend::parser::chumsky_spike::parse_program(&unary);
    assert!(!errors.is_empty(), "long unary chain must error cleanly");
}

#[test]
fn spike_expr_kinds_cover_literals() {
    let (expr, errors) = asc_frontend::parser::chumsky_spike::parse_expr("/ab+c/gi");
    assert!(errors.is_empty());
    assert!(matches!(
        expr.expect("regex").kind,
        ExprKind::Regex { pattern, flags } if pattern == "ab+c" && flags == "gi"
    ));
}

#[test]
fn spike_empty_and_metadata_and_eof_args() {
    // Whitespace-only script body: clean empty output.
    let (stmts, errors) = asc_frontend::parser::chumsky_spike::parse_program("\n    \n  ");
    assert!(errors.is_empty(), "errors: {errors:?}");
    assert_eq!(stmts.expect("stmts").len(), 0);
    // Broken metadata reports the inner call error (production
    // parses metadata as an array literal).
    let src = "package { [Bindable( public class C {} }";
    let prod_errors = parse_all(src).expect_err("production must reject");
    let spike_errors = asc_frontend::parser::chumsky_spike::parse_unit(src).1;
    assert_eq!(
        (
            spike_errors[0].line,
            spike_errors[0].column,
            spike_errors[0].message.as_str()
        ),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        ),
        "metadata first diag: spike {spike_errors:?} prod {prod_errors:?}"
    );
    // Missing argument at EOF: operand error precedes `)` error.
    let src = "f(";
    let prod_errors = parse_all(src).expect_err("production must reject");
    let spike_errors = asc_frontend::parser::chumsky_spike::parse_program(src).1;
    assert_eq!(
        (
            spike_errors[0].line,
            spike_errors[0].column,
            spike_errors[0].message.as_str()
        ),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        ),
        "eof-args first diag: spike {spike_errors:?} prod {prod_errors:?}"
    );
}

#[test]
fn spike_invalid_xml_recovers_following_declaration() {
    for src in [
        "var x:XML = <a></b>; var after = 1;",
        "var earlier = ; var x:XML = <a>\n</b>; var after = 1;",
    ] {
        let expected = parse_all(src).expect_err("handwritten parser rejects input");
        let (program, errors) = asc_frontend::parser::chumsky_spike::parse_unit(src);
        assert_eq!(errors.first(), expected.first(), "errors: {errors:?}");
        assert!(
            program.expect("recovered program").statements.iter().any(
                |stmt| matches!(stmt, Stmt::Var(def) if def.bindings.iter().any(|binding| binding.name == "after"))
            ),
            "recovery must reach the following declaration: {errors:?}"
        );
    }
    let (_, errors) =
        asc_frontend::parser::chumsky_spike::parse_unit("var x:XML = <a></b>; var after = 1;");
    assert_eq!(
        (errors[0].line, errors[0].column, errors[0].message.as_str()),
        (
            1,
            13,
            "Syntax error: XML does not have matching begin and end tags."
        )
    );
}
