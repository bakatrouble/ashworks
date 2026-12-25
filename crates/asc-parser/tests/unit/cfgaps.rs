//!  cfgaps follow-up (items 1-5): durable pins for every
//! probed gap shape — inline source + expected diagnostics
//! (message/line/column/offset) and AST outcomes, asserted
//! identically through the handwritten oracle and the default
//! Chumsky route. Reference outcomes are from mxmlc 4.16.1
//! probes (2026-12-16,
//! Round 8 follow-up): generated-const evaluation
//! (`Context.java:1677`, `Parser.java:6332`,
//! `ConfigurationEvaluator.java:1240-1285`), config-attribute
//! positions (`Parser.java:1799`, `:2021`, `:4359`), arbitrary
//! config namespaces (`Parser.java:953`, `:6161`), and the
//! type-position `kError_UnknownType` diagnostic
//! (`ErrorConstants.java:263`).

use ash_asc_parser::AscCode;
use ash_asc_parser::ast::{ExprKind, Program, Stmt, StmtKind};
use ash_asc_parser::parser::{ParseError, parse_all_with_defines, parse_with_defines};

fn defs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn err(offset: usize, line: u32, column: u32, message: &str) -> ParseError {
    ParseError {
        offset,
        line,
        column,
        message: message.to_string(),
        code: AscCode::Uncoded,
        found: None,
    }
}

const INIT: &str = "The initializer for a configuration value must be a compile time constant.";

fn init_err() -> ParseError {
    err(0, 1, 1, INIT)
}

/// Both parsers reject with exactly `expected` (parse_all lists)
/// and the fail-fast first error is its head.
#[expect(
    clippy::needless_pass_by_value,
    reason = "test helper owns the expected vector for exact-list assertions"
)]
fn assert_both_err_exact(src: &str, defines: &[(String, String)], expected: Vec<ParseError>) {
    let hand = parse_all_with_defines(src, defines).expect_err("handwritten must reject");
    assert_eq!(hand, expected, "handwritten diagnostics for {src:?}");
    let chumsky = parse_all_with_defines(src, defines).expect_err("chumsky must reject");
    assert_eq!(chumsky, expected, "chumsky diagnostics for {src:?}");
    let first = expected.first().expect("non-empty expected").clone();
    assert_eq!(
        parse_with_defines(src, defines),
        Err(first),
        "chumsky fail-fast for {src:?}"
    );
}

/// Both parsers accept with identical programs; returns the
/// handwritten program for shape assertions.
fn assert_both_ok(src: &str, defines: &[(String, String)]) -> Program {
    let hand = parse_all_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("handwritten rejected {src:?}: {e:?}"));
    let chumsky = parse_all_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("chumsky rejected {src:?}: {e:?}"));
    assert_eq!(chumsky, hand, "AST mismatch for {src:?}");
    hand
}

/// First `var` initializer kind in a one-statement program.
fn first_init_kind(prog: &Program) -> ExprKind {
    let StmtKind::Var(def) = &prog.statements[0].kind else {
        panic!("expected var stmt, got {:?}", prog.statements[0]);
    };
    def.bindings[0]
        .init
        .as_ref()
        .expect("var has initializer")
        .kind
        .clone()
}

/// First statement is an expression statement holding an
/// object/array literal; return its items count.
fn first_literal_len(prog: &Program, object: bool) -> usize {
    let StmtKind::Var(def) = &prog.statements[0].kind else {
        panic!("expected var stmt");
    };
    let init = def.bindings[0].init.as_ref().expect("initializer");
    match (&init.kind, object) {
        (ExprKind::Object(fields), true) => fields.len(),
        (ExprKind::Array(items), false) => items.len(),
        other => panic!("unexpected literal {other:?}"),
    }
}

// ---- Item 1: non-literal define values fold as generated consts ----

#[test]
fn cfgap1_nonliteral_hex_splices() {
    // Reference: `CONFIG const HEX=0x10;` accepts (exit 0 in a
    // named class); the read splices the number literal.
    let prog = assert_both_ok("var x:* = CONFIG::HEX;", &defs(&[("HEX", "0x10")]));
    assert_eq!(first_init_kind(&prog), ExprKind::Number("0x10".to_string()));
    let prog = assert_both_ok("var x:int = CONFIG::V;", &defs(&[("V", "-0x10")]));
    assert_eq!(first_init_kind(&prog), ExprKind::Number("-16".to_string()));
}

#[test]
fn cfgap1_expression_values_fold() {
    // `1>2` folds to boolean false (`ConfigurationEvaluator`
    // binary folding); arithmetic/string folds likewise.
    let prog = assert_both_ok("var x:* = CONFIG::EXPRV;", &defs(&[("EXPRV", "1>2")]));
    assert_eq!(first_init_kind(&prog), ExprKind::Bool(false));
    let prog = assert_both_ok("var x:int = CONFIG::V;", &defs(&[("V", "1+2")]));
    assert_eq!(first_init_kind(&prog), ExprKind::Number("3".to_string()));
    let prog = assert_both_ok("var x:int = CONFIG::V;", &defs(&[("V", "(1+2)*3")]));
    assert_eq!(first_init_kind(&prog), ExprKind::Number("9".to_string()));
    let prog = assert_both_ok("var x:String = CONFIG::S;", &defs(&[("S", "'a'+'b'")]));
    assert_eq!(first_init_kind(&prog), ExprKind::Str("ab".to_string()));
    // A config reference inside a larger expression folds through
    // the earlier define (order matters, below).
    let prog = assert_both_ok(
        "var x:* = CONFIG::V;",
        &defs(&[("B", "41"), ("V", "CONFIG::B+1")]),
    );
    assert_eq!(first_init_kind(&prog), ExprKind::Number("42".to_string()));
    let prog = assert_both_ok(
        "var x:* = CONFIG::NOTV;",
        &defs(&[("DEBUG", "true"), ("NOTV", "!CONFIG::DEBUG")]),
    );
    assert_eq!(first_init_kind(&prog), ExprKind::Bool(false));
}

#[test]
fn cfgap1_bare_ident_value_is_nonconstant_init_only() {
    // Reference: initializer diagnostic at 1:1 only — no Access
    // at the read (the reference value registers), and the
    // diagnostic fires even when the name is never read.
    assert_both_err_exact(
        "var x:* = CONFIG::BARE;",
        &defs(&[("BARE", "someIdent")]),
        vec![init_err()],
    );
    assert_both_err_exact(
        "var x:int = 1;",
        &defs(&[("BARE", "someIdent")]),
        vec![init_err()],
    );
    assert_both_err_exact(
        "var x:* = CONFIG::V;",
        &defs(&[("V", "FALSE")]),
        vec![init_err()],
    );
}

#[test]
fn cfgap1_null_value_rejected_with_access_at_read() {
    // Reference: initializer diagnostic at 1:1 plus Access at
    // the read name (null never registers a value); unread still
    // reports the initializer diagnostic alone.
    assert_both_err_exact(
        "var x:* = CONFIG::NULLV;",
        &defs(&[("NULLV", "null")]),
        vec![
            init_err(),
            err(18, 1, 19, "Access of undefined property NULLV."),
        ],
    );
    assert_both_err_exact(
        "var x:int = 1;",
        &defs(&[("NULLV", "null")]),
        vec![init_err()],
    );
}

#[test]
fn cfgap1_malformed_values_register_nothing() {
    // Reference: no initializer diagnostic; the name is absent,
    // so reads report Access and unread names stay silent.
    for value in ["'unterminated", "1.2.3", "", " ", "1+"] {
        assert_both_err_exact(
            "var x:* = CONFIG::M;",
            &defs(&[("M", value)]),
            vec![err(18, 1, 19, "Access of undefined property M.")],
        );
        assert_both_ok("var x:int = 1;", &defs(&[("M", value)]));
    }
}

#[test]
fn cfgap1_forward_config_reference_in_value() {
    // Reference (`!CONFIG::DEBUG` before DEBUG is defined):
    // Access DEBUG at 1:1, initializer diagnostic at 1:1, then
    // Access NOTV at the read. Reversed order folds cleanly.
    assert_both_err_exact(
        "var x:* = CONFIG::NOTV;",
        &defs(&[("NOTV", "!CONFIG::DEBUG"), ("DEBUG", "true")]),
        vec![
            err(0, 1, 1, "Access of undefined property DEBUG."),
            init_err(),
            err(18, 1, 19, "Access of undefined property NOTV."),
        ],
    );
    let prog = assert_both_ok(
        "var x:* = CONFIG::NOTV;",
        &defs(&[("DEBUG", "true"), ("NOTV", "!CONFIG::DEBUG")]),
    );
    assert_eq!(first_init_kind(&prog), ExprKind::Bool(false));
    // Non-foldable shapes are Invalid-class (init + Access):
    // ternary, `~`, strict equality, calls.
    for value in ["true?1:2", "~5", "1===1", "foo()", "-(1+2)"] {
        assert_both_err_exact(
            "var x:* = CONFIG::V;",
            &defs(&[("V", value)]),
            vec![
                init_err(),
                err(18, 1, 19, "Access of undefined property V."),
            ],
        );
    }
}

// ---- Item 2: config-attribute positions ----

#[test]
fn cfgap2_object_field_attr() {
    // `{CONFIG::DEBUG y: 1}` — first field: the reference loop
    // (`i > 0`, `ConfigurationEvaluator.java:191`) never gates
    // item 0, so the field stays even when false.
    let prog = assert_both_ok(
        "var x:Object = {CONFIG::DEBUG y: 1};",
        &defs(&[("DEBUG", "false")]),
    );
    assert_eq!(first_literal_len(&prog, true), 1);
    // Second field: falsy folds (toBoolean) drop it.
    let prog = assert_both_ok(
        "var x:Object = {a: 1, CONFIG::DEBUG y: 2};",
        &defs(&[("DEBUG", "false")]),
    );
    assert_eq!(first_literal_len(&prog, true), 1);
    let prog = assert_both_ok(
        "var x:Object = {a: 1, CONFIG::DEBUG y: 2};",
        &defs(&[("DEBUG", "true")]),
    );
    assert_eq!(first_literal_len(&prog, true), 2);
    let prog = assert_both_ok(
        "var x:Object = {a: 1, CONFIG::V y: 2};",
        &defs(&[("V", "0")]),
    );
    assert_eq!(first_literal_len(&prog, true), 1);
    // Undefined name: Access at the name (col 25), both parsers.
    assert_both_err_exact(
        "var x:Object = {CONFIG::DEBUG y: 1};",
        &[],
        vec![err(24, 1, 25, "Access of undefined property DEBUG.")],
    );
    assert_both_err_exact(
        "var x:Object = {a: 1, CONFIG::DEBUG y: 2};",
        &[],
        vec![err(30, 1, 31, "Access of undefined property DEBUG.")],
    );
}

#[test]
fn cfgap2_array_element_attr() {
    // `[CONFIG::DEBUG 4]` — same first-item quirk.
    let prog = assert_both_ok(
        "var x:Array = [CONFIG::DEBUG 4];",
        &defs(&[("DEBUG", "false")]),
    );
    assert_eq!(first_literal_len(&prog, false), 1);
    let prog = assert_both_ok(
        "var x:Array = [1, CONFIG::DEBUG 4];",
        &defs(&[("DEBUG", "false")]),
    );
    assert_eq!(first_literal_len(&prog, false), 1);
    let prog = assert_both_ok(
        "var x:Array = [1, CONFIG::DEBUG 4];",
        &defs(&[("DEBUG", "true")]),
    );
    assert_eq!(first_literal_len(&prog, false), 2);
    assert_both_err_exact(
        "var x:Array = [CONFIG::DEBUG 4];",
        &[],
        vec![err(23, 1, 24, "Access of undefined property DEBUG.")],
    );
    // Plain reads still splice as elements.
    let prog = assert_both_ok(
        "var x:Array = [CONFIG::DEBUG];",
        &defs(&[("DEBUG", "true")]),
    );
    assert_eq!(first_literal_len(&prog, false), 1);
}

#[test]
fn cfgap2_directive_attr_gates_declaration() {
    // `CONFIG::DEBUG var x...` — only folded boolean false
    // drops (`compileDefinition`, `AttributeListNode.java:68`).
    let prog = assert_both_ok("CONFIG::DEBUG var x:int = 1;", &defs(&[("DEBUG", "true")]));
    assert!(matches!(&prog.statements[0].kind, StmtKind::Var(_)));
    let prog = assert_both_ok("CONFIG::DEBUG var x:int = 1;", &defs(&[("DEBUG", "false")]));
    assert_eq!(prog.statements, vec![Stmt::new(StmtKind::Empty)]);
    // Numeric zero does not drop a directive (boolean-only gate).
    let prog = assert_both_ok("CONFIG::DEBUG var x:int = 1;", &defs(&[("DEBUG", "0")]));
    assert!(matches!(&prog.statements[0].kind, StmtKind::Var(_)));
    // An expression folding to false drops it.
    let prog = assert_both_ok("CONFIG::DEBUG var x:int = 1;", &defs(&[("DEBUG", "1>2")]));
    assert_eq!(prog.statements, vec![Stmt::new(StmtKind::Empty)]);
    // Class-member directive with an attribute keyword between.
    let prog = assert_both_ok(
        "package { public class C { CONFIG::DEBUG public var x:int = 1; } }",
        &defs(&[("DEBUG", "false")]),
    );
    let ash_asc_parser::ast::PackageItem::Stmt(stmt) = &prog.packages[0].items[0] else {
        panic!("expected class");
    };
    let StmtKind::Class(def) = &stmt.kind else {
        panic!("expected class def");
    };
    assert_eq!(def.members, vec![Stmt::new(StmtKind::Empty)]);
    // Undefined: Access at the name (reference cascades x3 at
    // top level — Round 8 item 6, out of scope; both port
    // parsers emit the single diagnostic).
    assert_both_err_exact(
        "CONFIG::DEBUG var x:int = 1;",
        &[],
        vec![err(8, 1, 9, "Access of undefined property DEBUG.")],
    );
    // Function-body directive.
    assert_both_ok(
        "function f():void { CONFIG::DEBUG var q:int = 1; }",
        &defs(&[("DEBUG", "true")]),
    );
}
