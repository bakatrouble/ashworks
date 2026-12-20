//! Semantics: argument coercions and counts, the BadNull/BadBool
//! family (assign/return/varinit/arg sites), null/undefined
//! comparisons, negative-uint literals, parameter-default checks,
//! strict-mode assignment targets, func-vs-inherited-slot
//! overrides, the Lint return-type warning, and user-namespace
//! URI identity — reference shapes from `Context.java:765-789`,
//! `ConstantEvaluator.java:1608-1645` + `:2182-2197` + `:3209-3233`,
//! `LintEvaluator.java:896-902` + `:1128-1165` + `:1307-1325` +
//! `:2026`, `FlowAnalyzer.java:3780-3814`.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver, Severity};

fn resolve_files(files: &[(&str, &str)]) -> Resolution {
    // These pins are strict-mode diagnostics (coercion/arity errors
    // are static-semantics-gated); `-strict=false` shapes call
    // `resolve_files_strict(.., false)` explicitly.
    resolve_files_strict(files, true)
}

fn resolve_files_strict(files: &[(&str, &str)], strict: bool) -> Resolution {
    let mut resolver = Resolver::new();
    resolver.set_strict(strict);
    for (path, src) in files {
        let program = parse(src).expect("fixture parses");
        resolver.add_source(path, &program);
    }
    resolver.finish()
}

fn resolve_one(src: &str) -> Resolution {
    resolve_files(&[("Test.as", src)])
}

fn messages(resolution: &Resolution, severity: Severity) -> Vec<String> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == severity)
        .map(|d| {
            d.message
                .split(" [at ")
                .next()
                .unwrap_or(&d.message)
                .to_string()
        })
        .collect()
}

fn errors(resolution: &Resolution) -> Vec<String> {
    messages(resolution, Severity::Error)
}

fn warnings(resolution: &Resolution) -> Vec<String> {
    messages(resolution, Severity::Warning)
}

const ARG_SRC: &str = "package {\npublic class Test {\npublic function f(n:Number):void {}\npublic function g():void { %s }\n}\n}\n";

#[test]
fn arg_literal_unrelated_type_errors() {
    let resolution = resolve_one(&ARG_SRC.replace("%s", "f(true);"));
    assert_eq!(
        errors(&resolution),
        vec!["Implicit coercion of a value of type Boolean to an unrelated type Number."],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn arg_null_into_number_warns() {
    let resolution = resolve_one(&ARG_SRC.replace("%s", "f(null);"));
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
    assert!(
        warnings(&resolution)
            .iter()
            .any(|w| w == "null used where a Number value was expected."),
        "{:?}",
        warnings(&resolution)
    );
}

#[test]
fn arg_negative_uint_literal_warns() {
    let src = "package {\npublic class Test {\npublic function f(n:uint):void {}\npublic function g():void { f(-1); }\n}\n}\n";
    let resolution = resolve_one(src);
    assert!(
        warnings(&resolution)
            .iter()
            .any(|w| w == "Negative value used where a uint (non-negative) value is expected."),
        "{:?}",
        warnings(&resolution)
    );
}

#[test]
fn arg_too_many_reports_coercion_then_count() {
    let resolution = resolve_one(&ARG_SRC.replace("%s", "f(true, \"x\");"));
    assert_eq!(
        errors(&resolution),
        vec![
            "Implicit coercion of a value of type Boolean to an unrelated type Number.",
            "Incorrect number of arguments.  Expected no more than 1.",
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn arg_too_few_reports_expected_count() {
    let resolution = resolve_one(&ARG_SRC.replace("%s", "f();"));
    assert_eq!(
        errors(&resolution),
        vec!["Incorrect number of arguments.  Expected 1."],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn validate_too_many_also_reports_literal_coercion() {
    let src = "package { public class Test { public function f(n:Number):void {} public function g():void { f(true, \"x\"); } } }";
    let diags = ash_asc_semantics::semantics::validate::check_sources(&[("Test.as", src)], true);
    let bodies: Vec<&str> = diags.iter().map(|d| d.body.as_str()).collect();
    assert_eq!(
        bodies,
        vec![
            "Implicit coercion of a value of type Boolean to an unrelated type Number.",
            "Incorrect number of arguments.  Expected no more than 1.",
        ],
        "{diags:?}"
    );
}

#[test]
fn validate_too_many_boolean_target_stays_count_only() {
    // Boolean-target mismatches are Lint warnings, and Lint never
    // runs on an errored unit: only the count error surfaces.
    let src = "package { public class Test { public function f(b:Boolean):void {} public function g():void { f(\"x\", 1); } } }";
    let diags = ash_asc_semantics::semantics::validate::check_sources(&[("Test.as", src)], true);
    let bodies: Vec<&str> = diags.iter().map(|d| d.body.as_str()).collect();
    assert_eq!(
        bodies,
        vec!["Incorrect number of arguments.  Expected no more than 1."],
        "{diags:?}"
    );
}

#[test]
fn return_null_into_boolean_warns_capital() {
    let src =
        "package {\npublic class Test {\npublic function g():Boolean { return null; }\n}\n}\n";
    let resolution = resolve_one(src);
    assert!(
        warnings(&resolution).iter().any(|w| w
            == "Null used where a Boolean value was expected.  The expression will be type coerced to Boolean."),
        "{:?}",
        warnings(&resolution)
    );
}

#[test]
fn assign_and_varinit_null_warn_lowercase() {
    let src = "package {\npublic class Test {\npublic function g():void { var n:int = null; n = null; var b:Number = null; }\n}\n}\n";
    let resolution = resolve_one(src);
    let warns = warnings(&resolution);
    assert!(
        warns
            .iter()
            .any(|w| w == "null used where a int value was expected."),
        "{warns:?}"
    );
    assert!(
        warns
            .iter()
            .any(|w| w == "null used where a Number value was expected."),
        "{warns:?}"
    );
}

#[test]
fn return_negative_int_into_uint_warns() {
    let src = "package {\npublic class Test {\npublic function g():uint { return -1; }\n}\n}\n";
    let resolution = resolve_one(src);
    assert!(
        warnings(&resolution)
            .iter()
            .any(|w| w == "Negative value used where a uint (non-negative) value is expected."),
        "{:?}",
        warnings(&resolution)
    );
}

#[test]
fn numeric_null_comparison_errors() {
    let src = "package {\npublic class Test {\npublic function g():void { var n:Number = 1; if (n == null) {} }\n}\n}\n";
    let resolution = resolve_one(src);
    assert_eq!(
        errors(&resolution),
        vec![
            "Comparison between a value with static type Number and a possibly unrelated type Null."
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn typed_undefined_comparison_warns() {
    let src = "package {\npublic class Test {\npublic function g():void { var s:String = \"x\"; if (s == undefined) {} }\n}\n}\n";
    let resolution = resolve_one(src);
    assert!(
        warnings(&resolution).iter().any(|w| w
            == "Variables of type String cannot be undefined. The value undefined will be type coerced to String before comparison."),
        "{:?}",
        warnings(&resolution)
    );
}

#[test]
fn param_default_family_mismatch_errors() {
    let src = "package {\npublic class Test {\npublic function f(n:Number = true):void {}\n}\n}\n";
    let resolution = resolve_one(src);
    assert_eq!(
        errors(&resolution),
        vec!["Incompatible default value of type Boolean where Number is expected."],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn param_default_nonconstant_errors() {
    let src = "package {\npublic class Test {\npublic function m():Number { return 1; }\npublic function f(n:Number = m()):void {}\n}\n}\n";
    let resolution = resolve_one(src);
    assert!(
        errors(&resolution)
            .iter()
            .any(|e| e == "Parameter initializer unknown or is not a compile-time constant."),
        "{:?}",
        errors(&resolution)
    );
}

#[test]
fn strict_assign_then_load_undeclared_errors_twice() {
    let src =
        "package {\npublic class Test {\npublic function g():void { s = true; var q = s; }\n}\n}\n";
    let resolution = resolve_files_strict(&[("Test.as", src)], true);
    assert_eq!(
        errors(&resolution),
        vec![
            "Access of undefined property s.",
            "Access of undefined property s."
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn strict_assign_before_var_declaration_is_clean() {
    let src = "package {\npublic class Test {\npublic function g():void { s = true; var s:Boolean; }\n}\n}\n";
    let resolution = resolve_files_strict(&[("Test.as", src)], true);
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn function_against_inherited_var_slot_errors() {
    let base = "package {\npublic class Base { public var x:int; }\n}\n";
    let sub = "package { import Base;\npublic class Test extends Base { public function x():void {} }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", sub)]);
    let errs = errors(&resolution);
    assert!(
        errs.iter().any(|e| e == "Incompatible override."),
        "{errs:?}"
    );
    assert!(
        errs.iter()
            .any(|e| e == "Overriding a function that is not marked for override."),
        "{errs:?}"
    );
}

#[test]
fn lint_missing_return_type_class_and_ctor() {
    let src = "package {\npublic class Test {\npublic function Test() {}\npublic function f() {}\npublic function g():Number { return 1; }\n}\n}\n";
    let resolution = resolve_one(src);
    let warns = warnings(&resolution);
    assert!(
        warns
            .iter()
            .any(|w| w == "return value for function 'f' has no type declaration."),
        "{warns:?}"
    );
    assert!(
        !warns.iter().any(|w| w.contains("function 'Test'")),
        "{warns:?}"
    );
    assert!(
        !warns.iter().any(|w| w.contains("function 'g'")),
        "{warns:?}"
    );
}

#[test]
fn lint_missing_return_type_getter_and_interface() {
    let src = "package {\npublic interface I { function f(); }\npublic class Test {\npublic function get x() { return 1; }\n}\n}\n";
    let resolution = resolve_one(src);
    let warns = warnings(&resolution);
    assert!(
        warns
            .iter()
            .any(|w| w == "return value for function 'f' has no type declaration."),
        "{warns:?}"
    );
    assert!(
        warns
            .iter()
            .any(|w| w == "return value for function 'x' has no type declaration."),
        "{warns:?}"
    );
}

#[test]
fn return_and_assign_int_to_string_error() {
    let src = "package {\npublic class Test {\npublic function g():String { return 7; }\npublic function h():void { var s:String = \"x\"; s = 7; }\n}\n}\n";
    let resolution = resolve_one(src);
    let errs = errors(&resolution);
    assert_eq!(
        errs,
        vec![
            "Implicit coercion of a value of type int to an unrelated type String.",
            "Implicit coercion of a value of type int to an unrelated type String.",
        ],
        "{errs:?}"
    );
}

#[test]
fn bool_to_object_return_and_assign_are_silent() {
    let src = "package {\npublic class Test {\npublic function g():Object { return true; }\npublic function h():void { var o:Object = 1; o = true; }\n}\n}\n";
    let resolution = resolve_one(src);
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn userns_same_uri_conflicts_diff_uri_does_not() {
    let base = "package {\ninternal namespace u = \"urn:x:shared\";\npublic class Base { u var x:int; }\n}\n";
    let same = "package { import Base;\ninternal namespace u = \"urn:x:shared\";\npublic class Test extends Base { u var x:int; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", same)]);
    assert!(
        errors(&resolution)
            .iter()
            .any(|e| e.contains("A conflict exists with inherited definition Base.x")),
        "{:?}",
        errors(&resolution)
    );

    let diff = "package { import Base;\ninternal namespace u = \"urn:x:other\";\npublic class Test extends Base { u var x:int; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", diff)]);
    assert!(
        !errors(&resolution)
            .iter()
            .any(|e| e.contains("A conflict exists with inherited definition")),
        "{:?}",
        errors(&resolution)
    );
}
