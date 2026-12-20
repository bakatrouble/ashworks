// SPDX-License-Identifier: LGPL-3.0-or-later
//! The operand table now lives in the Apache `abc` crate
//! (`ash_abc_core::operands`); this freezes its rendering through the
//! transplant wrapper (all 256 opcodes x minors 0, 16, 17) behind
//! an FNV-1a checksum. The checksum changed when the table moved
//! (Debug rendering of `ash_abc_core::operands::OperandDef` vs the former
//! local `OperandDef`); the table data itself is unchanged.
use ash_abc_core::operands::{PoolDomain, Width, operands_for};
use std::fmt::Write as _;

fn fnv1a64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[test]
fn operand_table_matches_frozen_rendering() {
    let mut out = String::new();
    for minor in [0u16, 16, 17] {
        for op in 0u8..=255u8 {
            writeln!(out, "{minor:04x}:{op:02x}:{:?}", operands_for(minor, op)).unwrap();
        }
    }
    assert_eq!(fnv1a64(out.as_bytes()), 0x9f51_0227_2f06_6abd);
}

/// The table's positions agree with the Apache `abc` crate's opcode
/// constants (the single source of truth for opcode numbers), and the
/// decimal-pool threshold is `abc`'s. Opcodes `ash_abc_core::op` does not define
/// yet (e.g. convert_m_p 0x7a) keep literal bytes in the table.
#[test]
fn table_agrees_with_abc_opcode_constants() {
    use ash_abc_core::operands::OperandDef;

    let layout = |width: Width, pool: PoolDomain| {
        [OperandDef {
            width,
            domain: pool,
        }]
    };

    // Branch family (S24 raw), then pool-carrying singles (U30 pool).
    let cases: [(u8, Width, PoolDomain); 11] = [
        (ash_abc_core::op::OP_IFNLT, Width::S24, PoolDomain::Raw),
        (ash_abc_core::op::OP_JUMP, Width::S24, PoolDomain::Raw),
        (ash_abc_core::op::OP_IFSTRICTNE, Width::S24, PoolDomain::Raw),
        (
            ash_abc_core::op::OP_PUSHSTRING,
            Width::U30,
            PoolDomain::String,
        ),
        (ash_abc_core::op::OP_PUSHINT, Width::U30, PoolDomain::Int),
        (ash_abc_core::op::OP_PUSHUINT, Width::U30, PoolDomain::UInt),
        (
            ash_abc_core::op::OP_PUSHDOUBLE,
            Width::U30,
            PoolDomain::Double,
        ),
        (
            ash_abc_core::op::OP_GETLEX,
            Width::U30,
            PoolDomain::Multiname,
        ),
        (
            ash_abc_core::op::OP_COERCE,
            Width::U30,
            PoolDomain::Multiname,
        ),
        (
            ash_abc_core::op::OP_NEWFUNCTION,
            Width::U30,
            PoolDomain::Method,
        ),
        (ash_abc_core::op::OP_NEWCLASS, Width::U30, PoolDomain::Class),
    ];
    for (op, width, pool) in cases {
        assert_eq!(
            operands_for(16, op),
            layout(width, pool),
            "opcode {op:#04x}"
        );
    }
    // lookupswitch: S24 default + Cases tail.
    assert_eq!(
        operands_for(16, ash_abc_core::op::OP_LOOKUPSWITCH).len(),
        2,
        "lookupswitch layout"
    );
    // Bare opcodes stay bare in both views.
    assert!(operands_for(16, ash_abc_core::op::OP_RETURNVOID).is_empty());
    assert!(operands_for(16, ash_abc_core::op::OP_NOP).is_empty());

    // Decimal threshold: below MINOR_WITH_DECIMAL convert_m_p (0x7a) is
    // bare; at/above it carries a raw U30.
    assert!(operands_for(16, 0x7a).is_empty());
    assert_eq!(
        operands_for(ash_abc_core::constant_pool::MINOR_WITH_DECIMAL, 0x7a),
        layout(Width::U30, PoolDomain::Raw)
    );

    // Branch-range constants really bracket 0x0c..=0x1a.
    assert_eq!(ash_abc_core::op::OP_IFNLT, 0x0c);
    assert_eq!(ash_abc_core::op::OP_IFSTRICTNE, 0x1a);
    assert_eq!(ash_abc_core::op::OP_LOOKUPSWITCH, 0x1b);
}
