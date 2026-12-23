// SPDX-License-Identifier: LGPL-3.0-or-later
//! Integer `i`/`u` suffix emission (slice 37): suffix forcing per
//! `ActionBlockEmitter.java:1733-1737` (strip) and `:1766-1778`
//! (Int/UintNumberConstant coercion).

use ash_abc_core::op::{OP_PUSHBYTE, OP_PUSHUINT};
use ash_abc_core::structured::Abc;

use super::emitter_fixtures::emit_src;

/// Whether any body contains the exact byte window.
fn any_body_has(abc: &Abc, window: &[u8]) -> bool {
    abc.bodies
        .iter()
        .any(|b| b.code.windows(window.len()).any(|w| w == window))
}

#[test]
fn uint_suffix_literal_emits_pushuint() {
    // Slice 37: `u` forces uint kind (ActionBlockEmitter.java:1735-1737
    // suffix strip + :1772-1778 UintNumberConstant coercion), even
    // for values in the int range.
    let (bytes, _) =
        emit_src("package { public class N { public function f():Object { return 5u; } } }");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert_eq!(abc.pool.uints, [0, 5], "uint pool");
    assert!(any_body_has(&abc, &[OP_PUSHUINT, 1]), "5u -> pushuint 1");
    assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 16, "minor");
}

#[test]
fn int_suffix_literal_emits_int_ladder() {
    // `i` forces int (ActionBlockEmitter.java:1733-1734,1770-1771):
    // in-range values take the signed ladder (pushbyte here).
    let (bytes, _) =
        emit_src("package { public class N { public function f():Object { return 5i; } } }");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert!(
        abc.pool.uints.len() <= 1,
        "no uint pool entries: {:?}",
        abc.pool.uints
    );
    assert!(any_body_has(&abc, &[OP_PUSHBYTE, 5]), "5i -> pushbyte 5");
}

#[test]
fn int_suffix_wraps_u32_range_into_i32() {
    // Java: >i32 values parse to Uint (es4) or Double, then
    // IntNumberConstant(result.intValue()) wraps (UintNumberConstant
    // .java:45-47 `(int)val`; DoubleNumberConstant.java:44 `(int)val`
    // saturates above u32 range — pinned separately below).
    let (bytes, _) = emit_src(
        "package { public class N { public function f():Object { return 3000000000i; } } }",
    );
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert!(
        abc.pool.ints.contains(&-1_294_967_296),
        "3000000000i wraps to -1294967296: {:?}",
        abc.pool.ints
    );
    assert!(abc.pool.uints.len() <= 1, "no uint pool entries");
}

#[test]
fn uint_suffix_wraps_above_u32() {
    // Java: >MAXUINT parses to Double, then
    // UintNumberConstant(result.uintValue()) launders through long
    // then (int) (DoubleNumberConstant.java:50-56): low 32 bits.
    let (bytes, _) = emit_src(
        "package { public class N { public function f():Object { return 4294967296u; } } }",
    );
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert_eq!(abc.pool.uints, [0, 0], "2^32 wraps to uint 0");
    assert!(any_body_has(&abc, &[OP_PUSHUINT, 1]), "wrap -> pushuint 1");
}

#[test]
fn hex_suffixes_force_kinds() {
    let (bytes, _) =
        emit_src("package { public class N { public function f():Object { return 0x10u; } } }");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert_eq!(abc.pool.uints, [0, 16], "0x10u -> uint 16");
    assert!(any_body_has(&abc, &[OP_PUSHUINT, 1]), "0x10u -> pushuint");
    let (bytes, _) =
        emit_src("package { public class N { public function f():Object { return 0x10i; } } }");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert!(abc.pool.uints.len() <= 1, "0x10i -> no uint entries");
    assert!(
        any_body_has(&abc, &[OP_PUSHBYTE, 16]),
        "0x10i -> pushbyte 16"
    );
}

#[test]
fn negated_suffix_literals_fold() {
    // Port folding (gen_negated_number): the suffix forces the
    // magnitude kind, then negation folds like a plain literal.
    let (bytes, _) =
        emit_src("package { public class N { public function f():Object { return -5i; } } }");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert!(
        any_body_has(&abc, &[OP_PUSHBYTE, 251]),
        "-5i -> pushbyte -5"
    );
    let (bytes, _) =
        emit_src("package { public class N { public function f():Object { return -5u; } } }");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert!(
        any_body_has(&abc, &[OP_PUSHBYTE, 251]),
        "-5u -> pushbyte -5"
    );
}

#[test]
fn uint_suffix_trait_default_kind() {
    let (bytes, _) = emit_src(
        "package { public class N { public static const K = 5u; public function f():Object { return K; } } }",
    );
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert_eq!(abc.pool.uints, [0, 5], "uint pool");
    let has_uint_default = abc
        .instances
        .iter()
        .flat_map(|i| &i.traits)
        .any(|t| t.value_kind == 0x04 && abc.pool.uints.get(t.value as usize) == Some(&5))
        || abc
            .classes
            .iter()
            .flat_map(|c| &c.traits)
            .any(|t| t.value_kind == 0x04 && abc.pool.uints.get(t.value as usize) == Some(&5));
    assert!(has_uint_default, "const K default kind is uint (0x04)");
}
