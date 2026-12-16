//! More Chumsky-spike comparisons (split from `chumsky_spike.rs` for the
//! layout cap): recovery, type arguments, packages, metadata and E4X.

use super::chumsky_spike::{
    prod_expr_shape, prod_stmts_shape, shape, spike_expr_shape, spike_stmts_shape,
};
use asc_frontend::ast::{ExprKind, Stmt};
use asc_frontend::parser::{parse_all_handwritten as parse_all, parse_handwritten as parse};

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
    // The reference matches XML token shapes, not tag names, so a single
    // mismatched close is accepted; keep the case that has a real earlier
    // error and still needs recovery to reach the following declaration.
    let src = "var earlier = ; var x:XML = <a>\n</b>; var after = 1;";
    let expected = parse_all(src).expect_err("handwritten parser rejects input");
    let (program, errors) = asc_frontend::parser::chumsky_spike::parse_unit(src);
    assert_eq!(errors.first(), expected.first(), "errors: {errors:?}");
    assert!(
        program.expect("recovered program").statements.iter().any(
            |stmt| matches!(stmt, Stmt::Var(def) if def.bindings.iter().any(|binding| binding.name == "after"))
        ),
        "recovery must reach the following declaration: {errors:?}"
    );
    // The reference matches XML token shapes, not tag names: a mismatched
    // close is accepted (master's lexer/XML semantics), so the spike must
    // accept it too rather than emit a no-matching-tag diagnostic.
    let (program, errors) =
        asc_frontend::parser::chumsky_spike::parse_unit("var x:XML = <a></b>; var after = 1;");
    assert!(errors.is_empty(), "errors: {errors:?}");
    assert!(program.is_some());
}
