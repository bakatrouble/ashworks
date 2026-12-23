//! A top-level ternary in `return` position converts its branches to
//! the declared return type: Java `ReturnStatementNode.evaluate`
//! coerces the return expression to `return_type`
//! (`ConstantEvaluator.java:2562`), and `Context.coerce` pushes that
//! coercion into each conditional branch with `force`
//! (`Context.java:682-700`). An untyped (`*`) return keeps the
//! common-branch-type conversion instead.

use super::emitter_fixtures::{emit_f_body, op_sequence};

#[test]
fn return_conditional_branches_coerce_to_return_type() {
    let bytes = emit_f_body(
        "public function f():Array {\
         var result:* = [1, 2];\
         return ((result == null) || (result is Array) || (result is flash.utils.Proxy) ? result : [result]);\
         }",
    );
    let ops = op_sequence(&bytes, "Main/f");
    let coerces = ops.iter().filter(|o| o.starts_with("Coerce {")).count();
    assert_eq!(
        coerces, 2,
        "both ternary branches coerce to the Array return type: {ops:?}"
    );
    // The only `coerce_a` is the `var result:*` store conversion.
    assert_eq!(
        ops.iter().filter(|o| *o == "coerce_a").count(),
        1,
        "branches must not fall back to coerce_a: {ops:?}"
    );
}

#[test]
fn star_return_conditional_keeps_common_type_conversion() {
    let bytes = emit_f_body(
        "public function h(flag:Boolean):* {\
         var result:* = [1, 2];\
         return (flag ? result : [result]);\
         }",
    );
    let ops = op_sequence(&bytes, "Main/h");
    assert!(
        ops.iter().all(|o| !o.starts_with("Coerce {")),
        "star return must not coerce branches to a named type: {ops:?}"
    );
    assert!(
        ops.iter().filter(|o| *o == "coerce_a").count() >= 2,
        "star return branches convert to *: {ops:?}"
    );
}
