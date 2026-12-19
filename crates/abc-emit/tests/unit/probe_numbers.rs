//! Java-derived number-literal classification (util-probe adaptation).
//!
//! Java references (`modules/asc/src/java/macromedia/asc/util/`):
//! - `IntNumberConstant` / `UintNumberConstant` /
//!   `DoubleNumberConstant` carry `number_type()` =
//!   `NumberUsage.use_int` / `use_uint` / `use_double`. The
//!   `ConstantEvaluator` classification the probe exercises: a
//!   decimal integer that fits `i32` is an int constant
//!   (`4294967295` in source is a *uint* constant: `uintValue()`
//!   returns the full `long`, `intValue()` wraps to `-1`), a float
//!   literal is a double constant (`1.5`: `intValue()` truncates to
//!   `1`, `uintValue()` launders through `long`), and `-7` is an int
//!   constant with `intValue() == -7`.
//!
//! The Rust port has no `NumberConstant` value types; classification
//! happens in the `abc` emitter (`number_const`: i32-fitting → int
//! kind `0x03`, u32-only → uint `0x04`, float → double `0x06`,
//! mirroring `ByteCodeFactory.ConstantValue`; expression emission
//! ladders small ints to `pushbyte`/`pushshort` within the int kind
//! and integral doubles to the int ladder, per Java `PushNumber`).
//! Parameter defaults expose the kind directly (`DefaultValue::
//! Int/Uint/Double`), so classification is asserted there, plus
//! pool placement for literals too large for the ladders.
//! `decimalValue()` / ES4 decimal constants and `NaN` literal text
//! (`"NaN"` toString) have no Rust counterpart — recorded in
//! `docs/workflow/probe-adaptation.md`.

use swf::avm2::types::DefaultValue;

use super::emitter_helpers::{emit_src, qname_parts, ruffle_abc};

/// `(kind-tag, pool value)` of the `n`th parameter default of method
/// `name`, resolved through the Ruffle constant pool.
fn default_of(src: &str, method: &str, param: usize) -> String {
    let (bytes, _) = emit_src(src);
    let abc = ruffle_abc(&bytes);
    let pool = &abc.constant_pool;
    // Method names live on the traits (MethodInfo name is empty):
    // find the trait by local name, then follow its method index.
    let method_idx = abc.instances[0]
        .traits
        .iter()
        .find_map(|t| {
            let (_, _, local) = qname_parts(pool, t.name)?;
            if local != method {
                return None;
            }
            match t.kind {
                swf::avm2::types::TraitKind::Method { method, .. } => Some(method.0),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("trait method {method}"));
    let m = &abc.methods[method_idx as usize];
    match &m.params[param].default_value {
        Some(DefaultValue::Int(i)) => format!("int:{}", pool.ints[(i.0 - 1) as usize]),
        Some(DefaultValue::Uint(i)) => format!("uint:{}", pool.uints[(i.0 - 1) as usize]),
        Some(DefaultValue::Double(i)) => {
            format!("double:{}", pool.doubles[(i.0 - 1) as usize])
        }
        other => panic!("unexpected default kind: {other:?}"),
    }
}

#[test]
fn defaults_classify_like_decimal_and_hex_number_constants() {
    // Decimal: IntNumberConstant(42) / UintNumberConstant(4294967295L) /
    // DoubleNumberConstant(1.5). Hex: 0xFFFFFFFF does not fit i32 -> uint;
    // 0x2A fits i32 -> int.
    let cases: [(&str, &[(usize, &str)]); 2] = [
        (
            "package { public class N { public function f(a:int = 42, b:uint = 4294967295, c:Number = 1.5):void {} } }",
            &[(0, "int:42"), (1, "uint:4294967295"), (2, "double:1.5")],
        ),
        (
            "package { public class N { public function f(a:uint = 0xFFFFFFFF, b:int = 0x2A):void {} } }",
            &[(0, "uint:4294967295"), (1, "int:42")],
        ),
    ];
    for (src, expected) in cases {
        for &(param, want) in expected {
            assert_eq!(default_of(src, "f", param), want);
        }
    }
}

#[test]
fn exponent_default_is_double_constant() {
    // Float syntax (exponent marker) classifies as double in a
    // constant position even when the value is integral.
    let src = "package { public class N { public function f(a:Number = 2e3):void {} } }";
    assert_eq!(default_of(src, "f", 0), "double:2000");
}

fn pools_of_return(literal: &str) -> (Vec<i32>, Vec<u32>, Vec<f64>) {
    let src = format!(
        "package {{ public class N {{ public function f():Number {{ return {literal}; }} }} }}"
    );
    let (bytes, _) = emit_src(&src);
    let pool = ruffle_abc(&bytes).constant_pool;
    (pool.ints, pool.uints, pool.doubles)
}

#[test]
fn large_literals_land_in_typed_pools() {
    // Beyond the pushbyte/pushshort ladders the typed pools show the
    // classification directly.
    let (ints, uints, _) = pools_of_return("100000");
    assert!(ints.contains(&100_000), "ints: {ints:?}");
    assert!(!uints.contains(&100_000), "uints: {uints:?}");
    // Negative int constant beyond the ladder (IntNumberConstant).
    let (ints, _, _) = pools_of_return("-100000");
    assert!(ints.contains(&-100_000), "ints: {ints:?}");
    // UintNumberConstant(u32::MAX) never wraps into the int pool.
    let (ints, uints, _) = pools_of_return("4294967295");
    assert_eq!(uints, vec![u32::MAX], "uints: {uints:?}");
    assert!(!ints.contains(&-1), "ints must not wrap: {ints:?}");
    // DoubleNumberConstant(1.5) interns a double.
    let (_, _, doubles) = pools_of_return("1.5");
    assert!(doubles.contains(&1.5), "doubles: {doubles:?}");
}
