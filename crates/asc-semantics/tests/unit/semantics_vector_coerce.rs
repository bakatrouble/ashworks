//! Semantics: Vector-family coercion (`Context.coerce`,
//! `Context.java:765-795` with `TypeValue.includes`,
//! `TypeValue.java:196-231`) and templatized `Vector.<T>.sort`
//! arity (`ConstantEvaluator.java:2175-2197`).
//!
//! Reference-verified shapes (binary SDK 4.16.1): any
//! non-Vector actual into a `Vector`/`Vector.<T>` target, and any
//! element-mismatched Vector pairing, is an unrelated-type error
//! at initializer/assignment/argument/return sites; return-site
//! widening (`Vector.<T>` ↔ `Vector.<*>`/bare) and fresh
//! `new Vector.<T>(…)` actuals into bare/untyped targets stay
//! silent. `Vector.<T>.sort` requires exactly one argument;
//! bare-`Vector`/`*` receivers stay dynamic.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver, Severity};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("Test.as", &program);
    resolver.finish()
}

fn errors(resolution: &Resolution) -> Vec<String> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            d.message
                .split(" [at ")
                .next()
                .unwrap_or(&d.message)
                .to_string()
        })
        .collect()
}

fn wrap(body: &str) -> String {
    format!("package {{\npublic class Test {{\npublic function g():void {{ {body} }}\n}}\n}}\n")
}

#[test]
fn array_actuals_into_vector_targets_error() {
    // Array actuals (literal or var) into typed and bare Vector
    // targets are unrelated-type errors.
    for (body, expected) in [
        (
            "var v:Vector.<int> = [7, 8];",
            vec![
                "Implicit coercion of a value of type Array to an unrelated type __AS3__.vec:Vector.<int>.",
            ],
        ),
        (
            "var a:Array = [7]; var v:Vector.<int> = a; var w:Vector = [7];",
            vec![
                "Implicit coercion of a value of type Array to an unrelated type __AS3__.vec:Vector.<int>.",
                "Implicit coercion of a value of type Array to an unrelated type __AS3__.vec:Vector.",
            ],
        ),
    ] {
        let resolution = resolve_one(&wrap(body));
        assert_eq!(
            errors(&resolution),
            expected,
            "{:?}",
            resolution.diagnostics
        );
    }
}

#[test]
fn element_mismatched_vector_pairings_error() {
    let resolution = resolve_one(&wrap(
        "var s:Vector.<*> = new Vector.<*>(); var w:Vector.<int> = s;",
    ));
    assert_eq!(
        errors(&resolution),
        vec![
            "Implicit coercion of a value of type __AS3__.vec:Vector.<*> to an unrelated type __AS3__.vec:Vector.<int>."
        ],
        "{:?}",
        resolution.diagnostics
    );
    let resolution = resolve_one(&wrap(
        "var s:Vector.<int> = new Vector.<int>(); var a:Array = s;",
    ));
    assert_eq!(
        errors(&resolution),
        vec![
            "Implicit coercion of a value of type __AS3__.vec:Vector.<int> to an unrelated type Array."
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn same_type_and_new_widening_are_silent() {
    // Identical types, vector literals, and fresh `new` actuals
    // into bare targets: no diagnostics.
    let resolution = resolve_one(&wrap(
        "var s:Vector.<int> = new Vector.<int>(); var w:Vector.<int> = s; var b:Vector = new Vector.<int>(); var lit:Vector.<int> = new <int>[7];",
    ));
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn return_widening_silent_but_param_widening_errors() {
    let ret = "package {\npublic class Test {\n\
        public function mk():Vector.<*> { return new Vector.<int>(); }\n\
        public function g():void { var v:Vector.<*> = mk(); }\n}\n}\n";
    let resolution = resolve_one(ret);
    assert!(
        errors(&resolution).is_empty(),
        "return widening: {:?}",
        resolution.diagnostics
    );
    let param = "package {\npublic class Test {\n\
        public function take(w:Vector.<*>):void {}\n\
        public function g():void { var s:Vector.<int> = new Vector.<int>(); take(s); }\n}\n}\n";
    let resolution = resolve_one(param);
    assert!(
        !errors(&resolution).is_empty(),
        "param widening of typed variable errors: {:?}",
        resolution.diagnostics
    );
}

#[test]
fn vector_sort_arity_exactly_one() {
    let no_arg = resolve_one(&wrap("var v:Vector.<int> = new Vector.<int>(); v.sort();"));
    assert_eq!(
        errors(&no_arg),
        vec!["Incorrect number of arguments.  Expected 1."],
        "{:?}",
        no_arg.diagnostics
    );
    let two_args = resolve_one(&wrap(
        "var v:Vector.<int> = new Vector.<int>(); v.sort(null, true);",
    ));
    assert_eq!(
        errors(&two_args),
        vec!["Incorrect number of arguments.  Expected no more than 1."],
        "{:?}",
        two_args.diagnostics
    );
    let one_arg = resolve_one(&wrap(
        "var v:Vector.<int> = new Vector.<int>(); v.sort(null);",
    ));
    assert!(
        errors(&one_arg).is_empty(),
        "one comparator arg: {:?}",
        one_arg.diagnostics
    );
}

#[test]
fn bare_vector_and_dynamic_sort_receivers_silent() {
    let resolution = resolve_one(&wrap(
        "var b:Vector = new Vector.<int>(); b.sort(); var s:* = new Vector.<int>(); s.sort(); var o:Object = new Vector.<int>(); o.sort();",
    ));
    assert!(
        errors(&resolution).is_empty(),
        "bare/dynamic receivers: {:?}",
        resolution.diagnostics
    );
}
