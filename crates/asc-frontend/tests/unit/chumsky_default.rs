//! Regression tests for the production default parser: `parse`/`parse_all`
//! and the compiler-driver entry points run the Chumsky grammar without an
//! `ASC_PARSER` opt-in; the handwritten parser stays reachable as an oracle.

use asc_frontend::parser::{
    parse, parse_all, parse_all_handwritten, parse_handwritten, parse_script_body,
    parse_script_body_all,
};

/// Input whose multi-error cascade is deliberately not ported to Chumsky
/// (Scope policy: cascade counts/positions beyond the first diagnostic are
/// soft). The default route must therefore differ from the handwritten
/// oracle — a direct proof that `parse_all` dispatches to Chumsky.
#[test]
fn default_parse_all_dispatches_to_chumsky() {
    let src = "foo {\npublic class A {\n}\n}\n\u{fffd}";
    let default_errors = parse_all(src).expect_err("both parsers reject");
    let hand_errors = parse_all_handwritten(src).expect_err("both parsers reject");
    assert_ne!(
        default_errors, hand_errors,
        "default parse_all must not be the handwritten parser"
    );
    // Chumsky's first diagnostic for this cascade is the speculative
    // expression statement's terminator error; the hand parser reports
    // the attribute error first.
    assert!(
        default_errors
            .iter()
            .any(|e| e.message.contains("expecting semicolon before leftbrace"))
    );
    assert!(
        !hand_errors
            .iter()
            .any(|e| e.message.contains("expecting semicolon before leftbrace"))
    );
}

/// The handwritten parser remains reachable through the explicit oracle
/// entry points, with its own (reference) diagnostics.
#[test]
fn handwritten_oracle_route_is_reachable() {
    let src = "foo {\npublic class A {\n}\n}\n\u{fffd}";
    let hand_errors = parse_all_handwritten(src).expect_err("must fail");
    assert_eq!(hand_errors.len(), 2, "{hand_errors:?}");
    assert!(
        hand_errors
            .iter()
            .any(|e| e.message == "The public attribute can only be used inside a package.")
    );
    // Fail-fast `parse` has an oracle route too (its first error comes
    // from the fail-fast path, not the recovered error list).
    let hand_error = parse_handwritten(src).expect_err("must fail");
    assert!(!hand_error.message.is_empty());
}

/// Valid sources produce the same AST through the default and oracle routes
/// (the default flip must not change accepted programs).
#[test]
fn default_and_oracle_agree_on_valid_units() {
    for src in [
        "package { public class C { public var x:int = 1; public function f():void {} } }",
        "var a:Array = [1, 2]; trace(a[0]);",
        "package { [Bindable] public class C { [Event(name=\"x\")] public var y:int; } }",
    ] {
        let default = parse(src).unwrap_or_else(|e| panic!("default rejected {src:?}: {e:?}"));
        let hand =
            parse_handwritten(src).unwrap_or_else(|e| panic!("oracle rejected {src:?}: {e:?}"));
        assert_eq!(default, hand, "AST mismatch for {src:?}");
    }
}

/// MXML `<Script>` bodies parse with `Class` block context by default, so
/// `public` members are legal without an opt-in.
#[test]
fn script_body_default_uses_class_context() {
    let src = "public var x:int = 1;\npublic function f():void {}";
    parse_script_body(src).unwrap_or_else(|e| panic!("default script body rejected: {e:?}"));
    parse_script_body_all(src)
        .unwrap_or_else(|e| panic!("default script body_all rejected: {e:?}"));
}

/// The reused worker thread survives a panicking job (panics propagate
/// to the caller); moved out of `src/` per the layout rules.
#[test]
fn worker_propagates_panics_and_remains_usable() {
    use asc_frontend::parser::chumsky_spike::on_worker;
    let result = std::panic::catch_unwind(|| on_worker(|| panic!("worker test panic")));
    assert!(result.is_err());
    assert_eq!(on_worker(|| 42), 42);
}
