//! Width behavior: short forms stay flat, long calls, arrays,
//! objects, binary chains and declarations break.

use ash_print::as2::PrintOptions;

use crate::as2::support::{assert_roundtrip_with, print_with};

fn narrow() -> PrintOptions {
    PrintOptions {
        max_width: 40,
        ..PrintOptions::default()
    }
}

#[test]
fn short_forms_stay_flat() {
    assert_eq!(
        print_with("var x = f(a, b) + [1, 2];", &PrintOptions::default()),
        "var x = f(a, b) + [1, 2];\n"
    );
}

#[test]
fn long_call_breaks_per_argument() {
    let src = "result = someFunction(argumentOne, argumentTwo, argumentThree);";
    let printed = print_with(src, &narrow());
    assert!(
        printed.contains("someFunction(\n"),
        "call should break:\n{printed}"
    );
    assert_roundtrip_with(src, &narrow());
}

#[test]
fn long_array_breaks() {
    let src = "var values = [100000001, 100000002, 100000003, 100000004];";
    let printed = print_with(src, &narrow());
    assert!(printed.contains("[\n"), "array should break:\n{printed}");
    assert_roundtrip_with(src, &narrow());
}

#[test]
fn long_object_breaks() {
    let src = "var config = {alpha: 100000001, beta: 100000002, gamma: 100000003};";
    let printed = print_with(src, &narrow());
    assert!(printed.contains("{\n"), "object should break:\n{printed}");
    assert_roundtrip_with(src, &narrow());
}

#[test]
fn long_binary_chain_breaks_before_operators() {
    let src = "var total = alphaValue + betaValue + gammaValue + deltaValue + epsilonValue;";
    let printed = print_with(src, &narrow());
    assert!(
        printed.contains("\n        + betaValue") || printed.contains("\n    + betaValue"),
        "chain should break before operators:\n{printed}"
    );
    assert_roundtrip_with(src, &narrow());
}

#[test]
fn nested_calls_fit_independently() {
    let src = "outer(inner(argumentOne, argumentTwo), fallbackValueThree, four);";
    let printed = print_with(src, &PrintOptions::default());
    assert_eq!(
        printed,
        "outer(inner(argumentOne, argumentTwo), fallbackValueThree, four);\n"
    );
    assert_roundtrip_with(src, &narrow());
}

#[test]
fn long_var_bindings_break() {
    let src = "var firstBinding = 100000001, secondBinding = 100000002, third = 3;";
    let printed = print_with(src, &narrow());
    assert!(printed.contains(",\n"), "bindings should break:\n{printed}");
    assert_roundtrip_with(src, &narrow());
}

#[test]
fn long_params_break() {
    let src = "function compute(alphaValue:Number, betaValue:Number, gammaValue:Number):Number { return alphaValue; }";
    let printed = print_with(src, &narrow());
    assert!(printed.contains("(\n"), "params should break:\n{printed}");
    assert_roundtrip_with(src, &narrow());
}
