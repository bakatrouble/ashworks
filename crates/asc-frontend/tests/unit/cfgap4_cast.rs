//! FLEX-164 cfgap4 follow-up: `as`/`is`/`instanceof` over qualified
//! config types. Parser-phase Access outcomes (both parsers, exact
//! diagnostics) and semantics-phase strict-gated coercion
//! (`ConstantEvaluator.java:1782-1787`, `Context.java:765-788`),
//! probed against reference mxmlc 4.16.1 (see Round 8 follow-up).

use asc_frontend::AscCode;
use asc_frontend::parser::define_parse::parse_with_defines;
use asc_frontend::parser::{
    ParseError, parse_all_handwritten_with_defines, parse_all_with_defines,
};
use asc_frontend::semantics::{Resolution, Resolver, Severity};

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

fn init_err() -> ParseError {
    err(
        0,
        1,
        1,
        "The initializer for a configuration value must be a compile time constant.",
    )
}

/// Parser-phase cast outcomes: identical exact diagnostic lists
/// through the handwritten oracle and the Chumsky route.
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
}

fn assert_both_ok(src: &str, defines: &[(String, String)]) {
    let hand = parse_all_handwritten_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("handwritten rejected {src:?}: {e:?}"));
    let spike = parse_all_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("chumsky rejected {src:?}: {e:?}"));
    assert_eq!(spike, hand, "AST mismatch for {src:?}");
}

#[test]
fn cfgap4_cast_undefined_config_name_access_at_name() {
    // `as CONFIG::N` with no define: Access at the name token.
    assert_both_err_exact(
        "var x:* = null as CONFIG::N;",
        &[],
        vec![err(26, 1, 27, "Access of undefined property N.")],
    );
    // Dotted tail on an undefined config name reports the name.
    assert_both_err_exact(
        "var x:* = null as CONFIG::NOPE.foo;",
        &[],
        vec![err(26, 1, 27, "Access of undefined property NOPE.")],
    );
    // Null/malformed defines register nothing: Access at name
    // (null also carries the 1:1 initializer diagnostic).
    assert_both_err_exact(
        "var x:* = null as CONFIG::N;",
        &defs(&[("N", "null")]),
        vec![
            init_err(),
            err(26, 1, 27, "Access of undefined property N."),
        ],
    );
    assert_both_err_exact(
        "var x:* = null as CONFIG::M;",
        &defs(&[("M", "1.2.3")]),
        vec![err(26, 1, 27, "Access of undefined property M.")],
    );
    // Bare-identifier defines register a reference: only the
    // initializer diagnostic (no cast diagnostic at all).
    assert_both_err_exact(
        "var x:* = null as CONFIG::N;",
        &defs(&[("N", "someIdent")]),
        vec![init_err()],
    );
    assert_both_err_exact(
        "var x:* = null as CONFIG::N.foo;",
        &defs(&[("N", "someIdent")]),
        vec![init_err()],
    );
}

#[test]
fn cfgap4_cast_non_config_namespace_access_at_qualifier() {
    // Undefined non-config namespaces evaluate the qualifier as
    // a load: Access at the qualifier token.
    assert_both_err_exact(
        "var x:* = null as APP::N;",
        &[],
        vec![err(18, 1, 19, "Access of undefined property APP.")],
    );
    assert_both_err_exact(
        "var x:* = null as ZZZ::N;",
        &[],
        vec![err(18, 1, 19, "Access of undefined property ZZZ.")],
    );
    assert_both_err_exact(
        "var x:* = null as foo::Bar.Baz;",
        &[],
        vec![err(18, 1, 19, "Access of undefined property foo.")],
    );
    // Star and bracket tails (the bracket qualifier never marks
    // a config name in the reference parser).
    assert_both_err_exact(
        "var x:* = null as CONFIG::*;",
        &[],
        vec![err(26, 1, 27, "Access of undefined property *.")],
    );
    assert_both_err_exact(
        "var x:* = null as CONFIG::[int];",
        &defs(&[("N", "42")]),
        vec![err(18, 1, 19, "Access of undefined property CONFIG.")],
    );
}

#[test]
fn cfgap4_cast_vector_and_apply_tails_accept() {
    // Reference accepts qualified config types inside apply-type
    // arguments and after an apply tail, defined or not.
    for src in [
        "var x:* = null as Vector.<CONFIG::N>;",
        "var x:* = null as Vector.<Vector.<CONFIG::N>>;",
        "var x:* = null as CONFIG::N.<int>;",
        "var x:Boolean = null is Vector.<CONFIG::N>;",
    ] {
        assert_both_ok(src, &[]);
        assert_both_ok(src, &defs(&[("N", "42")]));
    }
}

/// Resolve one cast source under `defines` + strictness; return
/// error diagnostics as `(message, line, column)` (trailer cut).
fn resolve_cast(src: &str, defines: &[(String, String)], strict: bool) -> Resolution {
    let program = parse_with_defines(src, defines).expect("cast source parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(strict);
    resolver.set_config_defines(defines);
    resolver.add_source("Test.as", &program);
    resolver.finish()
}

fn errors_of(resolution: &Resolution) -> Vec<(String, u32, u32)> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            (
                d.message
                    .split(" [at ")
                    .next()
                    .unwrap_or(&d.message)
                    .to_string(),
                d.span.line,
                d.span.column,
            )
        })
        .collect()
}

#[test]
fn cfgap4_cast_defined_const_coercion_strict() {
    // Folded const type operands coerce their value type to
    // `Class` (unrelated) at 1:1 under static semantics; the
    // type name follows the Java literal/fold typing.
    for (value, ty) in [
        ("42", "int"),
        ("0x10", "int"),
        ("-5", "int"),
        ("(42)", "int"),
        ("1.5", "Number"),
        ("1e3", "Number"),
        ("1+2", "Number"),
        ("5-8", "Number"),
        ("5/2", "Number"),
        ("1<<2", "int"),
        ("8>>1", "int"),
        ("6&3", "int"),
        ("6|3", "int"),
        ("6^3", "int"),
        ("-1>>>1", "Number"),
        ("4294967295", "Number"),
        ("'int'", "String"),
        ("'a'+'b'", "String"),
        ("true", "Boolean"),
        ("1<2", "Boolean"),
        ("1==1", "Boolean"),
        ("true&&false", "Boolean"),
        ("!true", "Boolean"),
    ] {
        let resolution = resolve_cast("var x:* = null as CONFIG::V;", &defs(&[("V", value)]), true);
        assert_eq!(
            errors_of(&resolution),
            vec![(
                format!("Implicit coercion of a value of type {ty} to an unrelated type Class."),
                1,
                1,
            )],
            "value {value:?}"
        );
    }
    // Non-CONFIG config namespaces fold identically.
    let resolution = resolve_cast(
        "var x:* = null as APP::N;",
        &defs(&[("APP::N", "42")]),
        true,
    );
    assert_eq!(
        errors_of(&resolution),
        vec![(
            "Implicit coercion of a value of type int to an unrelated type Class.".to_string(),
            1,
            1,
        )]
    );
    // `is` takes the same coercion; the operand value is
    // irrelevant (the type operand coerces, not the lhs).
    let resolution = resolve_cast(
        "var x:Boolean = 5 is CONFIG::N;",
        &defs(&[("N", "42")]),
        true,
    );
    assert_eq!(
        errors_of(&resolution),
        vec![(
            "Implicit coercion of a value of type int to an unrelated type Class.".to_string(),
            1,
            1,
        )]
    );
}

#[test]
fn cfgap4_cast_coercion_is_strict_gated() {
    // `-strict=false` accepts folded-const `as`/`is` casts.
    for src in [
        "var x:* = null as CONFIG::N;",
        "var x:Boolean = null is CONFIG::N;",
    ] {
        let resolution = resolve_cast(src, &defs(&[("N", "42")]), false);
        assert!(
            errors_of(&resolution).is_empty(),
            "{src:?}: {:?}",
            errors_of(&resolution)
        );
    }
}

#[test]
fn cfgap4_instanceof_defined_const_coercion_unconditional() {
    // The reference crashes in its logger for bare folded
    // `instanceof` types (even `-strict=false`); the port emits
    // the underlying coercion diagnostic in both modes.
    for strict in [true, false] {
        let resolution = resolve_cast(
            "var x:Boolean = null instanceof CONFIG::N;",
            &defs(&[("N", "42")]),
            strict,
        );
        assert_eq!(
            errors_of(&resolution),
            vec![(
                "Implicit coercion of a value of type int to an unrelated type Class.".to_string(),
                1,
                1,
            )],
            "strict={strict}"
        );
    }
}

#[test]
fn cfgap4_cast_dotted_defined_possibly_undefined() {
    // `CONFIG::N.foo` reads a member off the folded literal:
    // possibly-undefined access at `foo`, strict-gated.
    let resolution = resolve_cast(
        "var x:* = null as CONFIG::N.foo;",
        &defs(&[("N", "42")]),
        true,
    );
    assert_eq!(
        errors_of(&resolution),
        vec![(
            "Access of possibly undefined property foo through a reference with static type int."
                .to_string(),
            1,
            29,
        )]
    );
    let resolution = resolve_cast(
        "var x:* = null as CONFIG::N.foo.bar;",
        &defs(&[("N", "42")]),
        true,
    );
    assert_eq!(errors_of(&resolution).len(), 1);
    assert!(
        errors_of(&resolution)[0]
            .0
            .contains("possibly undefined property foo"),
        "{:?}",
        errors_of(&resolution)
    );
    let resolution = resolve_cast(
        "var x:* = null as CONFIG::N.foo;",
        &defs(&[("N", "42")]),
        false,
    );
    assert!(errors_of(&resolution).is_empty());
    // `instanceof` dotted takes the same strict-gated access.
    let resolution = resolve_cast(
        "var x:Boolean = null instanceof CONFIG::N.foo;",
        &defs(&[("N", "42")]),
        true,
    );
    assert_eq!(errors_of(&resolution).len(), 1);
    assert!(
        errors_of(&resolution)[0]
            .0
            .contains("possibly undefined property foo"),
        "{:?}",
        errors_of(&resolution)
    );
}
