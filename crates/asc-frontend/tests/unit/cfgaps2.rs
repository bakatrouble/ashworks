//! FLEX-38 cfgaps follow-up items 3-5 (see `cfgaps.rs` for items
//! 1-2): non-CONFIG namespaces, type-position diagnostics, and
//! script-body define threading, with exact expected outcomes
//! asserted identically through both parsers.

use asc_frontend::AscCode;
use asc_frontend::ast::{ExprKind, Program, Stmt};
use asc_frontend::parser::define_parse::{
    parse_all_handwritten_script_body_with_defines, parse_handwritten_script_body_with_defines,
    parse_script_body_all_with_defines, parse_script_body_with_defines,
};
use asc_frontend::parser::{
    ParseError, parse_all_handwritten_with_defines, parse_all_with_defines, parse_with_defines,
};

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
    }
}

/// Both parsers reject with exactly `expected` (parse_all lists)
/// and the fail-fast first error is its head.
#[allow(
    clippy::needless_pass_by_value,
    reason = "test helper owns the expected vector for exact-list assertions"
)]
fn assert_both_err_exact(src: &str, defines: &[(String, String)], expected: Vec<ParseError>) {
    let hand =
        parse_all_handwritten_with_defines(src, defines).expect_err("handwritten must reject");
    assert_eq!(hand, expected, "handwritten diagnostics for {src:?}");
    let spike = parse_all_with_defines(src, defines).expect_err("chumsky must reject");
    assert_eq!(spike, expected, "chumsky diagnostics for {src:?}");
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
    let hand = parse_all_handwritten_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("handwritten rejected {src:?}: {e:?}"));
    let spike = parse_all_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("chumsky rejected {src:?}: {e:?}"));
    assert_eq!(spike, hand, "AST mismatch for {src:?}");
    hand
}

/// First `var` initializer kind in a one-statement program.
fn first_init_kind(prog: &Program) -> ExprKind {
    let Stmt::Var(def) = &prog.statements[0] else {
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
    let Stmt::Var(def) = &prog.statements[0] else {
        panic!("expected var stmt");
    };
    let init = def.bindings[0].init.as_ref().expect("initializer");
    match (&init.kind, object) {
        (ExprKind::Object(fields), true) => fields.len(),
        (ExprKind::Array(items), false) => items.len(),
        other => panic!("unexpected literal {other:?}"),
    }
}

// ---- Item 3: non-CONFIG namespaces ----

#[test]
fn cfgap3_non_config_namespace_splices() {
    // `-define=APP::version,...` reads splice in Java (any
    // config namespace); keys carry the namespace.
    let prog = assert_both_ok(
        "var x:* = APP::version;",
        &defs(&[("APP::version", "'1.0'")]),
    );
    assert_eq!(first_init_kind(&prog), ExprKind::Str("1.0".to_string()));
    let prog = assert_both_ok(
        "var x:int = APP::version;",
        &defs(&[("APP::version", "42")]),
    );
    assert_eq!(first_init_kind(&prog), ExprKind::Number("42".to_string()));
    // Blocks and directives under APP work the same.
    assert_both_ok(
        "function f():void { APP::FLAG { trace(1); } }",
        &defs(&[("APP::FLAG", "true")]),
    );
    let prog = assert_both_ok(
        "function f():void { APP::FLAG { trace(1); } }",
        &defs(&[("APP::FLAG", "false")]),
    );
    let Stmt::Function(def) = &prog.statements[0] else {
        panic!("expected function");
    };
    assert_eq!(def.body.as_ref().expect("body"), &vec![Stmt::Empty]);
    assert_both_ok("APP::FLAG var x:int = 1;", &defs(&[("APP::FLAG", "true")]));
    // Object/array attrs under APP.
    let prog = assert_both_ok(
        "var x:Object = {a: 1, APP::DEBUG y: 2};",
        &defs(&[("APP::DEBUG", "false")]),
    );
    assert_eq!(first_literal_len(&prog, true), 1);
}

#[test]
fn cfgap3_undefined_rules_by_namespace() {
    // APP named by the define list is a config namespace:
    // other names under it are undefined-property errors.
    assert_both_err_exact(
        "var x:* = APP::other;",
        &defs(&[("APP::v", "42")]),
        vec![err(15, 1, 16, "Access of undefined property other.")],
    );
    // APP never named: plain qualified reads stay qualified.
    assert_both_ok("var x:* = APP::version;", &[]);
    assert_both_ok("var x:* = config::DEBUG;", &defs(&[("DEBUG", "true")]));
    // In-source `config namespace APP;` joins the set
    // (`Parser.java:6161`): reads of undefined names error.
    assert_both_err_exact(
        "config namespace APP;\nvar x:* = APP::v;",
        &[],
        vec![err(37, 2, 16, "Access of undefined property v.")],
    );
}

// ---- Item 4: type position ----

#[test]
fn cfgap4_type_position_unknown_type() {
    // Reference: `Type was not found or was not a compile-time
    // constant: .` at the name token, defined or not.
    assert_both_err_exact(
        "var x:CONFIG::N;",
        &defs(&[("N", "42")]),
        vec![err(
            14,
            1,
            15,
            "Type was not found or was not a compile-time constant: .",
        )],
    );
    assert_both_err_exact(
        "var x:CONFIG::N;",
        &[],
        vec![err(
            14,
            1,
            15,
            "Type was not found or was not a compile-time constant: .",
        )],
    );
    // Any qualified type, at the last name token; the argument
    // is the trailing dotted segment after `::`.
    assert_both_err_exact(
        "var x:foo::Bar.Baz;",
        &[],
        vec![err(
            15,
            1,
            16,
            "Type was not found or was not a compile-time constant: Baz.",
        )],
    );
    assert_both_err_exact(
        "var x:APP::N;",
        &defs(&[("APP::N", "42")]),
        vec![err(
            11,
            1,
            12,
            "Type was not found or was not a compile-time constant: .",
        )],
    );
    // Return/parameter/vector-argument positions behave alike.
    for src in [
        "function f():CONFIG::N { return null; }",
        "function f(a:CONFIG::N):void {}",
        "var x:Vector.<CONFIG::N>;",
    ] {
        let hand = parse_all_handwritten_with_defines(src, &defs(&[("N", "42")]))
            .expect_err("type position must reject");
        let spike = parse_all_with_defines(src, &defs(&[("N", "42")]))
            .expect_err("type position must reject");
        assert_eq!(spike, hand, "type diagnostics for {src:?}");
        assert_eq!(hand.len(), 1, "single diagnostic for {src:?}: {hand:?}");
        assert!(
            hand[0]
                .message
                .starts_with("Type was not found or was not a compile-time constant: "),
            "{src:?}: {}",
            hand[0].message
        );
    }
}

// ---- Item 5: script-body entry points ----

#[test]
fn cfgap5_script_body_defines_splice_and_error() {
    // The .as program-body control and the MXML script body
    // share define semantics (reference parses script bodies
    // in the generated class under the same ASC context).
    let body = "var y:* = CONFIG::DEBUG;";
    let d = defs(&[("DEBUG", "true")]);
    let hand =
        parse_handwritten_script_body_with_defines(body, &d).expect("handwritten script body");
    let spike = parse_script_body_with_defines(body, &d).expect("chumsky script body");
    assert_eq!(spike, hand);
    assert_eq!(first_init_kind(&hand), ExprKind::Bool(true));
    // Fully-recovered entry points agree too.
    let hand_all = parse_all_handwritten_script_body_with_defines(body, &d)
        .expect("handwritten script body_all");
    let spike_all = parse_script_body_all_with_defines(body, &d).expect("chumsky script body_all");
    assert_eq!(spike_all, hand_all);
    // Hex/non-literal values fold in script bodies as well.
    let hex = parse_script_body_with_defines("var y:* = CONFIG::HEX;", &defs(&[("HEX", "0x10")]))
        .expect("hex script body");
    assert_eq!(first_init_kind(&hex), ExprKind::Number("0x10".to_string()));
    // Undefined reads error identically in both parsers.
    let expected = vec![err(18, 1, 19, "Access of undefined property DEBUG.")];
    assert_eq!(
        parse_all_handwritten_script_body_with_defines(body, &[]).expect_err("must reject"),
        expected
    );
    assert_eq!(
        parse_script_body_all_with_defines(body, &[]).expect_err("must reject"),
        expected
    );
    // Config blocks in script bodies splice on the folded value.
    let prog = parse_script_body_with_defines(
        "CONFIG::DEBUG { public var x:int = 1; }",
        &defs(&[("DEBUG", "false")]),
    )
    .expect("block script body");
    assert_eq!(prog.statements, vec![Stmt::Empty]);
    // Fail-fast agrees with parse_all's head.
    assert_eq!(
        parse_handwritten_script_body_with_defines(body, &[]),
        Err(err(18, 1, 19, "Access of undefined property DEBUG."))
    );
    assert_eq!(
        parse_script_body_with_defines(body, &[]),
        Err(err(18, 1, 19, "Access of undefined property DEBUG."))
    );
}

// ---- Block truthiness under the folded model (item 1/2 seam) ----

#[test]
fn cfgap_block_truthiness_is_folded_boolean_only() {
    // `compileDefinition` defaults true; only folded Bool(false)
    // drops — 0, '', 1 keep the body (reference probes).
    for (value, kept) in [
        ("0", true),
        ("''", true),
        ("1", true),
        ("1+2", true),
        ("1>2", false),
        ("1<2", true),
    ] {
        let prog = assert_both_ok(
            "function f():void { CONFIG::V { trace(1); } }",
            &defs(&[("V", value)]),
        );
        let Stmt::Function(def) = &prog.statements[0] else {
            panic!("expected function");
        };
        let body = def.body.as_ref().expect("body");
        assert_eq!(body.len(), 1, "value {value:?}");
        assert_eq!(
            matches!(body[0], Stmt::Block(_)),
            kept,
            "value {value:?} kept={kept}"
        );
    }
}
