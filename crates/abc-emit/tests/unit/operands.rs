//! Operand layout table: frozen rendering checksum, version gates,
//! and a decode-walk over a real emitted body.

use super::emitter_fixtures::{emit_src, ruffle_abc};
use ash_abc_core::op::*;
use ash_abc_core::operands::{
    PoolDomain, Width, is_branch, is_lookupswitch, is_representable, is_version_gated_numeric,
    operands_for,
};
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
            for def in operands_for(minor, op) {
                let _ = writeln!(out, "{minor:04x}:{op:02x}:{:?}/{:?}", def.width, def.domain);
            }
            if operands_for(minor, op).is_empty() {
                let _ = writeln!(out, "{minor:04x}:{op:02x}:bare");
            }
        }
    }
    assert_eq!(fnv1a64(out.as_bytes()), 0xb626_ed8e_a2f3_345e);
}

#[test]
fn gated_numeric_pushes_are_unsupported() {
    for gated in [OP_PUSHFLOAT, OP_PUSHDECIMAL, OP_PUSHFLOAT4] {
        assert!(is_version_gated_numeric(gated), "op {gated:#04x}");
        assert!(!is_representable(16, gated), "op {gated:#04x} on 46.16");
        let defs = operands_for(16, gated);
        assert_eq!(defs.len(), 1, "op {gated:#04x}");
        assert_eq!(defs[0].width, Width::U30);
        assert_eq!(defs[0].domain, PoolDomain::Unsupported);
    }
    assert!(is_representable(16, OP_PUSHSTRING));
    assert!(!is_version_gated_numeric(OP_PUSHSTRING));
}

#[test]
fn convert_m_p_twin_gated_by_minor() {
    // convert_m_p gains its operand only on minor >= 17.
    assert!(operands_for(16, OP_CONVERT_M_P).is_empty());
    let defs = operands_for(17, OP_CONVERT_M_P);
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].width, Width::U30);
    assert_eq!(defs[0].domain, PoolDomain::Raw);
    assert_eq!(ash_abc_core::MINOR_WITH_DECIMAL, 17);
}

#[test]
fn branch_lookupswitch_and_debug_shapes() {
    for op in [OP_JUMP, OP_IFNLT, OP_IFSTRICTNE] {
        assert!(is_branch(op), "op {op:#04x}");
    }
    assert!(!is_branch(OP_LOOKUPSWITCH));
    assert!(is_lookupswitch(OP_LOOKUPSWITCH));
    let sw = operands_for(16, OP_LOOKUPSWITCH);
    assert_eq!(sw.len(), 2);
    assert_eq!(sw[0].width, Width::S24);
    assert_eq!(sw[1].width, Width::Cases);

    // debug: U8, U30 string, U8, U30.
    let dbg = operands_for(16, OP_DEBUG);
    let widths: Vec<Width> = dbg.iter().map(|d| d.width).collect();
    assert_eq!(widths, [Width::U8, Width::U30, Width::U8, Width::U30]);
    assert_eq!(dbg[1].domain, PoolDomain::String);
}

#[test]
fn spot_check_pool_domains() {
    let cases: [(u8, PoolDomain); 9] = [
        (OP_PUSHNAMESPACE, PoolDomain::Namespace),
        (OP_CALLINTERFACE, PoolDomain::Class),
        (OP_NEWCLASS, PoolDomain::Class),
        (OP_GETLEX, PoolDomain::Multiname),
        (OP_DELDESCENDANTS, PoolDomain::Multiname),
        (OP_FINDDEF, PoolDomain::Multiname),
        (OP_PUSHINT, PoolDomain::Int),
        (OP_PUSHUINT, PoolDomain::UInt),
        (OP_PUSHDOUBLE, PoolDomain::Double),
    ];
    for (op, want) in cases {
        let defs = operands_for(16, op);
        assert_eq!(defs.len(), 1, "op {op:#04x}");
        assert_eq!(defs[0].domain, want, "op {op:#04x}");
    }
    // callstatic: method index + argc; callmethod: method + argc (raw).
    let cs = operands_for(16, OP_CALLSTATIC);
    assert_eq!(cs.len(), 2);
    assert_eq!(cs[0].domain, PoolDomain::Method);
    assert_eq!(cs[1].domain, PoolDomain::Raw);
    let cm = operands_for(16, OP_CALLMETHOD);
    assert_eq!(cm.len(), 2);
    assert!(cm.iter().all(|d| d.domain == PoolDomain::Raw));
    assert_eq!(
        operands_for(16, OP_GETOUTERSCOPE)[0].domain,
        PoolDomain::Raw
    );
}

/// Read a U30 at `pos`, advancing past it. Panics on truncation
/// (the walk test only feeds well-formed emitted bodies).
fn read_u30(code: &[u8], pos: &mut usize) -> u32 {
    let mut value: u32 = 0;
    let mut shift = 0u32;
    loop {
        let byte = code[*pos];
        *pos += 1;
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

/// Walk one body with the layout table; returns bytes consumed and
/// whether a branch / lookupswitch was seen.
fn walk_body(code: &[u8], minor: u16) -> (usize, bool, bool) {
    let mut pos = 0usize;
    let (mut saw_branch, mut saw_switch) = (false, false);
    while pos < code.len() {
        let op = code[pos];
        pos += 1;
        saw_branch |= is_branch(op);
        saw_switch |= is_lookupswitch(op);
        for def in operands_for(minor, op) {
            match def.width {
                Width::U8 | Width::S8 => pos += 1,
                Width::S16 | Width::U30 => {
                    let _ = read_u30(code, &mut pos);
                }
                Width::S24 => pos += 3,
                Width::Cases => {
                    let count = read_u30(code, &mut pos);
                    pos += (usize::try_from(count).unwrap_or(0) + 1) * 3;
                }
            }
        }
    }
    (pos, saw_branch, saw_switch)
}

#[test]
fn decode_walk_consumes_real_emitted_bodies() {
    let (bytes, _stats) = emit_src(
        r#"package {
            public class Flow {
                public function run(n:int):int {
                    var total:int = 0;
                    for (var i:int = 0; i < n; i += 1) {
                        if (i == 2) { continue; }
                        if (i > 10) { break; }
                        switch (i) {
                            case 0: total += 1; break;
                            case 1: total += 2; break;
                            default: total += i; break;
                        }
                    }
                    try { throw new Error("boom"); } catch (e:Error) { total += 10; }
                    return total;
                }
            }
        }"#,
    );
    let abc = ruffle_abc(&bytes);
    assert!(!abc.method_bodies.is_empty());
    let (mut any_branch, mut any_switch) = (false, false);
    for body in &abc.method_bodies {
        let (consumed, branch, switch) = walk_body(&body.code, abc.minor_version);
        assert_eq!(
            consumed,
            body.code.len(),
            "walk desync in body for method {}",
            body.method.as_u30()
        );
        any_branch |= branch;
        any_switch |= switch;
    }
    assert!(any_branch, "emitted bodies contain branches");
    assert!(any_switch, "emitted bodies contain lookupswitch");
}
