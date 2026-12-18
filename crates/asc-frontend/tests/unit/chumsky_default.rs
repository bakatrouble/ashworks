//! Regression tests for the sole production parser: `parse`/`parse_all`
//! and the compiler-driver entry points run the Chumsky grammar
//! unconditionally (FLEX-237 retired the handwritten oracle).

use asc_frontend::parser::{parse, parse_all, parse_script_body, parse_script_body_all};

/// The soft-cascade input from the migration era: with the
/// attribute-temp-before-block port (`foo {` is silent), the sole
/// parser now produces the reference cascade exactly — the
/// attribute error and the lex error only.
#[test]
fn default_parse_all_cascade_shape() {
    let src = "foo {\npublic class A {\n}\n}\n\u{fffd}";
    let errors = parse_all(src).expect_err("must fail");
    let got: Vec<(u32, u32, &str)> = errors
        .iter()
        .map(|e| (e.line, e.column, e.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                2,
                1,
                "The public attribute can only be used inside a package."
            ),
            (5, 1, "Syntax error."),
        ],
        "got {errors:?}"
    );
}

/// Valid sources parse through the sole parser (the default flip
/// must not change accepted programs).
#[test]
fn valid_units_parse() {
    for src in [
        "package { public class C { public var x:int = 1; public function f():void {} } }",
        "var a:Array = [1, 2]; trace(a[0]);",
        "package { [Bindable] public class C { [Event(name=\"x\")] public var y:int; } }",
    ] {
        parse(src).unwrap_or_else(|e| panic!("sole parser rejected {src:?}: {e:?}"));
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
