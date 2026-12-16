//! `CONFIG::` define splicing parity (FLEX-38): the Chumsky grammar
//! (via `parse_with_defines` / `parse_all_with_defines`) must match the
//! handwritten oracle (`parse_*_handwritten_with_defines`) on ASTs
//! (spans included) and full diagnostic lists for define shapes.
//! Reference rules were probed against mxmlc 4.16.1 and ported in
//! the cfgaps follow-up (expression define values fold as generated
//! consts, config-attribute positions splice/drop, any config
//! namespace works, type positions report `kError_UnknownType`);
//! per-gap exact-diagnostic pins live in `cfgaps.rs`.

use asc_frontend::parser::{
    parse_all_handwritten_with_defines, parse_all_with_defines, parse_handwritten_with_defines,
    parse_with_defines,
};

use super::chumsky_spike::shape;

fn defs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

/// Both parsers accept, with identical ASTs (spans included) through
/// both the recovery (`*_all`) and fail-fast entry points.
fn assert_both_ok(src: &str, defines: &[(String, String)]) {
    let hand = parse_all_handwritten_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("handwritten rejected {src:?}: {e:?}"));
    let spike = parse_all_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("chumsky rejected {src:?}: {e:?}"));
    assert_eq!(spike, hand, "parse_all_with_defines mismatch for {src:?}");
    let hand_ff = parse_handwritten_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("handwritten ff rejected {src:?}: {e:?}"));
    let spike_ff = parse_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("chumsky ff rejected {src:?}: {e:?}"));
    assert_eq!(spike_ff, hand_ff, "parse_with_defines mismatch for {src:?}");
}

/// Like [`assert_both_ok`] but compares shapes with spans stripped:
/// for member-selector cases whose qualifier span differs between the
/// parsers for pre-existing, define-unrelated reasons (`obj.ns::name`
/// spans the qualifier from the dot in the hand parser, from the name
/// in the spike).
fn assert_both_ok_shape(src: &str, defines: &[(String, String)]) {
    let hand = parse_all_handwritten_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("handwritten rejected {src:?}: {e:?}"));
    let spike = parse_all_with_defines(src, defines)
        .unwrap_or_else(|e| panic!("chumsky rejected {src:?}: {e:?}"));
    assert_eq!(shape(&spike), shape(&hand), "shape mismatch for {src:?}");
}

/// Both parsers reject with identical full diagnostic lists.
/// Fail-fast compares the single first error.
fn assert_both_err(src: &str, defines: &[(String, String)]) {
    let hand =
        parse_all_handwritten_with_defines(src, defines).expect_err("handwritten must reject");
    let spike = parse_all_with_defines(src, defines).expect_err("chumsky must reject");
    assert_eq!(
        spike, hand,
        "parse_all_with_defines diagnostics for {src:?}"
    );
    let hand_ff =
        parse_handwritten_with_defines(src, defines).expect_err("handwritten ff must reject");
    let spike_ff = parse_with_defines(src, defines).expect_err("chumsky ff must reject");
    assert_eq!(spike_ff, hand_ff, "parse_with_defines error for {src:?}");
}

const CORE: &[(&str, &str)] = &[
    ("DEBUG", "true"),
    ("RELEASE", "false"),
    ("N", "42"),
    ("NEG", "-5"),
    ("PI", "3.5"),
    ("EXP", "1e3"),
    ("HEX", "0x10"),
    ("NAME", "'\"hi\"'"),
    ("S1", "'abc'"),
    ("S2", "\"a\\n\""),
    ("EMPTYSTR", "''"),
    ("ZERO", "0"),
    ("EXPRV", "1>2"),
    ("NOTV", "!CONFIG::DEBUG"),
    ("SPACEFALSE", " false "),
    ("A", "true"),
    ("B", "false"),
    ("V", "'\"x\"'"),
];

#[test]
fn define_literal_values_splice_in_expressions() {
    let d = defs(CORE);
    for src in [
        "var x:* = CONFIG::DEBUG;",
        "var x:* = CONFIG::RELEASE;",
        "var x:int = CONFIG::N;",
        "var x:int = CONFIG::NEG;",
        "var x:* = CONFIG::PI;",
        "var x:* = CONFIG::EXP;",
        "var x:String = CONFIG::S1;",
        "var x:String = CONFIG::S2;",
        "var x:String = CONFIG::EMPTYSTR;",
        // Single-quoted define text splices verbatim (inner kept).
        "var x:String = CONFIG::NAME;",
        "var x:* = !CONFIG::DEBUG;",
        "var x:* = -CONFIG::N;",
        "var x:* = CONFIG::DEBUG && CONFIG::N;",
        "var x:* = CONFIG::S1.length;",
        "var x:* = CONFIG::S1[0];",
        "var x:* = CONFIG::N();",
        "const C:int = CONFIG::N;",
        "function f():void { trace(CONFIG::DEBUG ? \"dbg\" : \"rel\"); }",
        "function f():void { if (CONFIG::DEBUG) { trace(1); } }",
        "function f(x:int):void { switch (x) { case CONFIG::N: trace(1); break; } }",
        // Fabricated-corpus CONFIGX body shapes.
        "function f():void { if (!CONFIG::A) { trace(\"na\"); } else if (CONFIG::V == \"x\") { trace(\"vx\"); } else { trace(\"o\"); } }",
        "function f():void { var s:String = CONFIG::V; trace(s); }",
    ] {
        assert_both_ok(src, &d);
    }
}

#[test]
fn define_expression_values_fold_to_constants() {
    let d = defs(CORE);
    for src in [
        "var x:* = CONFIG::HEX;",
        "var x:* = CONFIG::EXPRV;",
        "var x:* = CONFIG::NOTV;",
    ] {
        assert_both_ok(src, &d);
    }
    // Bare-identifier values are non-constant initializers: the
    // entry diagnostic fires (exact shape pinned in cfgaps.rs).
    assert_both_err("var x:* = CONFIG::BARE;", &defs(&[("BARE", "someIdent")]));
    assert_both_err(
        "var x:* = CONFIG::BARE.foo;",
        &defs(&[("BARE", "someIdent")]),
    );
    // Empty and malformed values register nothing: reads report
    // Access of undefined property.
    assert_both_err("var x:* = CONFIG::E;", &defs(&[("E", "")]));
    assert_both_err("var x:* = CONFIG::M;", &defs(&[("M", "'unterminated")]));
    assert_both_err("var x:* = CONFIG::M;", &defs(&[("M", "1.2.3")]));
}

#[test]
fn config_blocks_splice_on_trimmed_not_false() {
    let d = defs(CORE);
    for src in [
        "function f():void { CONFIG::DEBUG { trace(1); } }",
        "function f():void { CONFIG::RELEASE { trace(1); } }",
        "function f():void { CONFIG::ZERO { trace(1); } }",
        "function f():void { CONFIG::EMPTYSTR { trace(1); } }",
        "function f():void { CONFIG::SPACEFALSE { trace(1); } }",
        "function f():void { CONFIG::A { trace(\"a\"); } CONFIG::B { trace(\"never\"); } }",
    ] {
        assert_both_ok(src, &d);
    }
    // An empty value registers nothing (malformed generated
    // const), so the block read is undefined.
    assert_both_err(
        "function f():void { CONFIG::E { trace(1); } }",
        &defs(&[("E", "")]),
    );
    // Excluded bodies are still parsed: syntax errors surface.
    assert_both_err("function f():void { CONFIG::RELEASE { var ; } }", &d);
}

#[test]
fn undefined_config_names_error_at_the_name() {
    let d = defs(CORE);
    // Expression reads, with no defines and with other defines present.
    assert_both_err("var x:* = CONFIG::NOPE;", &[]);
    assert_both_err("var x:* = CONFIG::NOPE;", &d);
    assert_both_err("var x:String = CONFIG::NOPE;", &[]);
    assert_both_err("var x:* = CONFIG::DEBUG;", &[]);
    // Two undefined reads: both parsers report both.
    assert_both_err(
        "function f():void { var a:* = CONFIG::NOPE1; var b:* = CONFIG::NOPE2; }",
        &d,
    );
    // Blocks.
    assert_both_err("function f():void { CONFIG::NOPE { trace(1); } }", &[]);
    assert_both_err("function f():void { CONFIG::NOPE { trace(1); } }", &d);
    // A define-file key that is not the read name does not define it.
    assert_both_err("var x:* = CONFIG::ns;", &defs(&[("ns::name", "true")]));
}

#[test]
fn config_statement_positions_follow_the_hand_rules() {
    let d = defs(CORE);
    // Not a block (no `{`): expression statements splice or error.
    assert_both_ok("function f():void { CONFIG::DEBUG; }", &d);
    assert_both_err("function f():void { CONFIG::DEBUG; }", &[]);
    assert_both_ok("function f():void { CONFIG::N++; }", &d);
    assert_both_ok("function f():void { CONFIG::N = 3; }", &d);
    // Directive-attribute and array-attr forms splice.
    assert_both_ok("CONFIG::DEBUG var x:int = 1;", &d);
    assert_both_ok("var x:* = [CONFIG::DEBUG 4];", &d);
    // Type position: the UnknownType diagnostic in both parsers.
    assert_both_err("var x:CONFIG::N;", &d);
    // Only the exact `CONFIG` identifier splices.
    assert_both_ok("var x:* = config::DEBUG;", &d);
    assert_both_ok("var x:* = CONFIG::*;", &d);
    assert_both_ok("var x:* = CONFIG::[\"DEBUG\"];", &d);
    assert_both_ok("var x:* = APP::version;", &d);
    assert_both_ok_shape("var x:* = obj.CONFIG::DEBUG;", &d);
    assert_both_ok("var x:* = @CONFIG::DEBUG;", &d);
    assert_both_ok_shape("var x:* = obj.@CONFIG::DEBUG;", &d);
}

#[test]
fn define_override_last_wins_and_sets_compose() {
    assert_both_ok("var x:* = CONFIG::A;", &defs(&[("A", "1"), ("A", "2")]));
    assert_both_ok(
        "function f():void { CONFIG::A { trace(1); } }",
        &defs(&[("A", "false"), ("A", "true")]),
    );
    assert_both_ok(
        "function f():void { CONFIG::A { trace(1); } }",
        &defs(&[("A", "true"), ("A", "false"), ("B", "1")]),
    );
}

#[test]
fn empty_define_set_matches_handwritten_oracle() {
    // Valid sources (no CONFIG reads) agree through the default route.
    assert_both_ok("package { public class C { public var x:int = 1; } }", &[]);
    assert_both_ok("var a:Array = [1, 2]; trace(a[0]);", &[]);
    // Undefined CONFIG reads error identically with no defines at all.
    assert_both_err("var x:* = CONFIG::DEBUG;", &[]);
}
