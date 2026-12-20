//! More Chumsky-chumsky comparisons (split from `chumsky_grammar.rs` for the
//! layout cap): recovery, type arguments, packages, metadata and E4X.

use super::chumsky_grammar::{
    chumsky_expr_shape, chumsky_stmts_shape, prod_expr_shape, prod_stmts_shape, shape,
};
use ash_asc_parser::ast::{ExprKind, StmtKind};
use ash_asc_parser::parser::{parse, parse_all};

#[test]
fn chumsky_insert_recovery_missing_paren() {
    let src = "var x = (1 + 2;";
    let (stmts, errors) = ash_asc_parser::parser::chumsky::parse_program(src);
    assert!(stmts.is_some(), "insert recovery keeps the statement");
    let prod_errors = parse_all(src).expect_err("production fails");
    assert_eq!(
        (errors[0].line, errors[0].column, errors[0].message.as_str()),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        ),
        "first diagnostic differs: chumsky {errors:?} prod {prod_errors:?}"
    );
}

#[test]
fn chumsky_delete_recovery_skips_junk_and_continues() {
    let src = "var x@ = 1; var y = 2;";
    let (stmts, errors) = ash_asc_parser::parser::chumsky::parse_program(src);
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
        stmts.iter().any(
            |s| matches!(&s.kind, StmtKind::Var(def) if def.bindings.iter().any(|b| b.name == "y"))
        ),
        "recovery should reach the second var: {stmts:?}"
    );
}

#[test]
fn chumsky_recovers_after_missing_operand() {
    let (stmts, errors) =
        ash_asc_parser::parser::chumsky::parse_program("var x = 1 + ; var y = 2;");
    assert!(!errors.is_empty());
    let stmts = stmts.expect("recovered stmts");
    assert!(
        stmts.iter().any(
            |s| matches!(&s.kind, StmtKind::Var(def) if def.bindings.iter().any(|b| b.name == "y"))
        ),
        "second var should survive: {stmts:?}"
    );
}

#[test]
fn chumsky_gt_split_nested_type_args() {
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
            chumsky_stmts_shape(src),
            prod_stmts_shape(src),
            "gt-split shape mismatch for {src:?}"
        );
    }
    assert_eq!(
        chumsky_expr_shape("a >> b"),
        prod_expr_shape("a >> b"),
        "shift must not split outside type arguments"
    );
    assert_eq!(
        chumsky_expr_shape("a >>> b"),
        prod_expr_shape("a >>> b"),
        "unsigned shift must not split outside type arguments"
    );
}

pub(crate) fn prod_unit_shape(src: &str) -> String {
    let prog = parse(src).expect("production parses unit");
    shape(&prog)
}

pub(crate) fn chumsky_unit_shape(src: &str) -> String {
    let (prog, errors) = ash_asc_parser::parser::chumsky::parse_unit(src);
    assert!(errors.is_empty(), "chumsky errors for {src:?}: {errors:?}");
    shape(&prog.expect("chumsky unit"))
}

#[test]
fn chumsky_package_units_match_production() {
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
            chumsky_unit_shape(src),
            prod_unit_shape(src),
            "unit shape mismatch for {src:?}"
        );
    }
}

#[test]
fn chumsky_interface_matches_production() {
    let src = "package { public interface I extends J { function m(x:int):int; public function get v():int; } }";
    assert_eq!(chumsky_unit_shape(src), prod_unit_shape(src));
}

#[test]
fn chumsky_check_attr_first_diag_matches_production() {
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
        let chumsky_errors = if *is_unit {
            ash_asc_parser::parser::chumsky::parse_unit(src).1
        } else {
            ash_asc_parser::parser::chumsky::parse_program(src).1
        };
        assert_eq!(
            (
                chumsky_errors[0].line,
                chumsky_errors[0].column,
                chumsky_errors[0].message.as_str()
            ),
            (
                prod_errors[0].line,
                prod_errors[0].column,
                prod_errors[0].message.as_str()
            ),
            "check_attr first diag mismatch for {src:?}: chumsky {chumsky_errors:?} prod {prod_errors:?}"
        );
    }
}

#[test]
fn chumsky_deep_inputs_error_cleanly() {
    // Deep nesting: guarded recursion must produce a clean error,
    // never a stack overflow (policy: untrusted input).
    let deep_parens = format!("var x = {}1{};", "(".repeat(1100), ")".repeat(1100));
    let (_, errors) = ash_asc_parser::parser::chumsky::parse_program(&deep_parens);
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("input nested too deeply")),
        "deep parens errors: {errors:?}"
    );
    let deep_blocks = format!("package {{ {}x();{} }}", "{".repeat(1100), "}".repeat(1100));
    let (_, errors) = ash_asc_parser::parser::chumsky::parse_unit(&deep_blocks);
    assert!(!errors.is_empty(), "deep blocks must error: {errors:?}");
    // Long binary chain: capped, error instead of deep-spine drop overflow.
    let chain = format!("var x = {};", vec!["a"; 1000].join("+"));
    let (_, errors) = ash_asc_parser::parser::chumsky::parse_program(&chain);
    assert!(!errors.is_empty(), "long chain must error cleanly");
    // Long prefix-unary chain (past the 1024 parse-depth budget).
    let unary = format!("var x = {}a;", "-".repeat(1100));
    let (_, errors) = ash_asc_parser::parser::chumsky::parse_program(&unary);
    assert!(!errors.is_empty(), "long unary chain must error cleanly");
}

#[test]
fn chumsky_expr_kinds_cover_literals() {
    let (expr, errors) = ash_asc_parser::parser::chumsky::parse_expr("/ab+c/gi");
    assert!(errors.is_empty());
    assert!(matches!(
        expr.expect("regex").kind,
        ExprKind::Regex { pattern, flags } if pattern == "ab+c" && flags == "gi"
    ));
}

#[test]
fn chumsky_empty_and_metadata_and_eof_args() {
    // Whitespace-only script body: clean empty output.
    let (stmts, errors) = ash_asc_parser::parser::chumsky::parse_program("\n    \n  ");
    assert!(errors.is_empty(), "errors: {errors:?}");
    assert_eq!(stmts.expect("stmts").len(), 0);
    // Broken metadata reports the inner call error (production
    // parses metadata as an array literal).
    let src = "package { [Bindable( public class C {} }";
    let prod_errors = parse_all(src).expect_err("production must reject");
    let chumsky_errors = ash_asc_parser::parser::chumsky::parse_unit(src).1;
    assert_eq!(
        (
            chumsky_errors[0].line,
            chumsky_errors[0].column,
            chumsky_errors[0].message.as_str()
        ),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        ),
        "metadata first diag: chumsky {chumsky_errors:?} prod {prod_errors:?}"
    );
    // Missing argument at EOF: operand error precedes `)` error.
    let src = "f(";
    let prod_errors = parse_all(src).expect_err("production must reject");
    let chumsky_errors = ash_asc_parser::parser::chumsky::parse_program(src).1;
    assert_eq!(
        (
            chumsky_errors[0].line,
            chumsky_errors[0].column,
            chumsky_errors[0].message.as_str()
        ),
        (
            prod_errors[0].line,
            prod_errors[0].column,
            prod_errors[0].message.as_str()
        ),
        "eof-args first diag: chumsky {chumsky_errors:?} prod {prod_errors:?}"
    );
}

#[test]
fn chumsky_invalid_xml_recovers_following_declaration() {
    // The reference matches XML token shapes, not tag names, so a single
    // mismatched close is accepted; keep the case that has a real earlier
    // error and still needs recovery to reach the following declaration.
    let src = "var earlier = ; var x:XML = <a>\n</b>; var after = 1;";
    let expected = parse_all(src).expect_err("handwritten parser rejects input");
    let (program, errors) = ash_asc_parser::parser::chumsky::parse_unit(src);
    assert_eq!(errors.first(), expected.first(), "errors: {errors:?}");
    assert!(
        program.expect("recovered program").statements.iter().any(
            |stmt| matches!(&stmt.kind, StmtKind::Var(def) if def.bindings.iter().any(|binding| binding.name == "after"))
        ),
        "recovery must reach the following declaration: {errors:?}"
    );
    // The reference matches XML token shapes, not tag names: a mismatched
    // close is accepted (master's lexer/XML semantics), so the chumsky must
    // accept it too rather than emit a no-matching-tag diagnostic.
    let (program, errors) =
        ash_asc_parser::parser::chumsky::parse_unit("var x:XML = <a></b>; var after = 1;");
    assert!(errors.is_empty(), "errors: {errors:?}");
    assert!(program.is_some());
}
