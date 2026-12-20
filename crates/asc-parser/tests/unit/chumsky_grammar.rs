//! Chumsky grammar harness: the same sources are parsed by the
//! production entry points and by the grammar-direct drivers;
//! AST shapes (spans stripped) and first diagnostics are compared.

use ash_asc_parser::ast::{Expr, StmtKind};
use ash_asc_parser::parser::{parse, parse_all};

#[test]
fn chumsky_depth_errors_preserve_prior_errors_and_resume() {
    let src = format!(
        "var bad = ; var deep = {}1; var after = 2;",
        "!".repeat(1100)
    );
    let (program, errors) = ash_asc_parser::parser::chumsky::parse_program(&src);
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
        statements.iter().any(
            |s| matches!(&s.kind, StmtKind::Var(v) if v.bindings.iter().any(|b| b.name == "after"))
        ),
        "{statements:?}"
    );
}

#[test]
fn chumsky_direct_deep_expression_reports_depth() {
    let src = format!("{}1", "!".repeat(1100));
    let (_, errors) = ash_asc_parser::parser::chumsky::parse_expr(&src);
    assert!(
        errors
            .first()
            .is_some_and(|e| e.message.contains("too deeply")),
        "{errors:?}"
    );
}

#[test]
fn chumsky_depth_first_diagnostics_match_handwritten() {
    let inputs = [
        format!("var x = {}1;", "!".repeat(1100)),
        format!("var x; x = {}1;", "x=".repeat(1100)),
        format!("var x = y{};", ".a".repeat(300)),
        format!("var x:{}int{};", "Vector.<".repeat(1100), ">".repeat(1100)),
    ];
    for src in inputs {
        for src in [
            src.clone(),
            format!("package {{ class C {{ function f():void {{ {src} }} }} }}"),
        ] {
            let expected = parse_all(&src).expect_err("handwritten rejects");
            let (_, actual) = ash_asc_parser::parser::chumsky::parse_unit(&src);
            assert_eq!(actual.first(), expected.first(), "{src:.80}");
        }
    }
}

#[test]
fn chumsky_depth_boundaries_match_handwritten_acceptance() {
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
        let (_, actual) = ash_asc_parser::parser::chumsky::parse_unit(&src);
        assert_eq!(actual.is_empty(), expected, "{src:.80}: {actual:?}");
    }
}

#[test]
fn chumsky_recovery_cascades_match_handwritten() {
    let cases = [
        "package { class C { function f():int ]{ return 1; } } }",
        "package { class C { function f():void { for eachx (var i in [1]) {} return; } } }",
        "package { class C { function f():void { return null + ; } } }",
        "\n<![CDATA[\nimport mx.controls.Alert;\n[Bindable]\npublic var title:String = \"hi\";\npublic function go():String { return title; }\n",
        "*k 'value'g",
        "a\u{0}b;",
    ];
    for src in cases {
        let expected = parse_all(src).expect_err("handwritten rejects");
        let (_, actual) = ash_asc_parser::parser::chumsky::parse_unit(src);
        assert_eq!(actual, expected, "{src:?}");
    }
    // Repeated undefined CONFIG names are a cascade-count difference
    // (Scope policy soft metric): the hard gate is the first diagnostic.
    let src = "package { class C { function f():void { CONFIG::DEBUG { trace(1); } CONFIG::RELEASE { trace(2); } } } }";
    let expected = parse_all(src).expect_err("handwritten rejects");
    let (_, actual) = ash_asc_parser::parser::chumsky::parse_unit(src);
    assert_eq!(actual.first(), expected.first());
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
pub(crate) fn prod_expr_shape(src: &str) -> String {
    let prog = parse(&format!("var x = {src};")).expect("production parses");
    let StmtKind::Var(def) = &prog.statements[0].kind else {
        panic!("expected var");
    };
    let init: &Expr = def.bindings[0].init.as_ref().expect("initializer");
    shape(init)
}

pub(crate) fn chumsky_expr_shape(src: &str) -> String {
    let (expr, errors) = ash_asc_parser::parser::chumsky::parse_expr(src);
    assert!(errors.is_empty(), "chumsky errors for {src:?}: {errors:?}");
    shape(&expr.expect("chumsky expr"))
}

#[test]
fn chumsky_expr_shapes_match_production() {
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
            chumsky_expr_shape(src),
            prod_expr_shape(src),
            "shape mismatch for {src:?}"
        );
    }
}

pub(crate) fn prod_stmts_shape(src: &str) -> String {
    let prog = parse(src).expect("production parses");
    shape(&prog.statements)
}

pub(crate) fn chumsky_stmts_shape(src: &str) -> String {
    let (stmts, errors) = ash_asc_parser::parser::chumsky::parse_program(src);
    assert!(errors.is_empty(), "chumsky errors for {src:?}: {errors:?}");
    shape(&stmts.expect("chumsky stmts"))
}

#[test]
fn chumsky_stmt_shapes_match_production() {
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
            chumsky_stmts_shape(src),
            prod_stmts_shape(src),
            "shape mismatch for {src:?}"
        );
    }
}
