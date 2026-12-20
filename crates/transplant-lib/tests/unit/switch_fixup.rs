// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch/case target stability when an operand grows in width.
//!
//! A `lookupswitch` plus a `jump` spanning a `newclass` whose index grows
//! from 1 to 2 bytes: after `apply_delta`, every branch/case target must
//! still resolve to the same instruction, and the fixup must survive a
//! decode/encode round trip.
use ash_abc_core::operands::PoolDomain;
use ash_transplant_lib::cast;
use ash_transplant_lib::codec::{CodeModel, apply_delta, decode, encode_model, insn_width};

/// `lookupswitch` at 0, `jump` at 11 over a `newclass` at 15, `returnvoid`
/// at 17. Switch default targets the `newclass`, case 0 the `returnvoid`,
/// case 1 the `jump`; the `jump` targets the `returnvoid`.
fn switch_over_growth() -> Vec<u8> {
    vec![
        0x1b, 0x0f, 0x00, 0x00, // lookupswitch, default +15
        0x01, // case count 1
        0x11, 0x00, 0x00, // case 0: +17 -> returnvoid
        0x0b, 0x00, 0x00, // case 1: +11 -> jump
        0x10, 0x02, 0x00, 0x00, // jump +2 -> returnvoid
        0x58, 0x01, // newclass 1
        0x47, // returnvoid
    ]
}

/// Branch target: address after the instruction plus offset (FFDec
/// `getTargetAddress`). Switch target: instruction address plus offset.
fn branch_target(addr: i64, width: usize, off: u32) -> i64 {
    addr + cast::to_i64(width) + i64::from(cast::wrap_i32(off))
}

fn switch_target(addr: i64, off: u32) -> i64 {
    addr + i64::from(cast::wrap_i32(off))
}

fn addrs(model: &CodeModel) -> Vec<i64> {
    model.insns.iter().map(|i| i.addr).collect()
}

/// Decode the fixture; assert the expected switch/jump/newclass/returnvoid
/// layout.
fn decoded() -> CodeModel {
    let model = decode(&switch_over_growth(), 16);
    assert_eq!(model.insns.len(), 4);
    assert_eq!(model.tail, Vec::<u8>::new());
    assert_eq!(addrs(&model), vec![0, 11, 15, 17]);
    assert_eq!(model.insns[0].op, 0x1b);
    assert_eq!(model.insns[0].ops.len(), 4); // default, count, 2 cases
    assert_eq!(model.insns[0].ops[1].pool, PoolDomain::Raw);
    assert_eq!(model.insns[0].ops[1].value, 1);
    assert_eq!(model.insns[1].op, 0x10);
    model
}

/// Grow the `newclass` index 1 -> 0x2000 (1 byte -> 2 bytes) and fix up the
/// code around it (delta +1 at addr 15).
fn grown(mut model: CodeModel) -> CodeModel {
    let old_w = insn_width(&model.insns[2]);
    model.insns[2].ops[0].value = 0x2000;
    assert_eq!((old_w, insn_width(&model.insns[2])), (2, 3));
    apply_delta(&mut model, &mut [], 15, 1);
    model
}

/// Every target resolves to the same instruction as before growth.
fn assert_targets(model: &CodeModel, ret: i64) {
    assert_eq!(switch_target(0, model.insns[0].ops[0].value), 15);
    assert_eq!(switch_target(0, model.insns[0].ops[2].value), ret);
    assert_eq!(switch_target(0, model.insns[0].ops[3].value), 11);
    let jump_w = insn_width(&model.insns[1]);
    assert_eq!(branch_target(11, jump_w, model.insns[1].ops[0].value), ret);
}

#[test]
fn switch_targets_survive_operand_growth() {
    let before = decoded();
    assert_targets(&before, 17);
    assert_eq!(before.insns[0].ops[1].value, 1); // case count untouched

    let after = grown(before);
    // Default stays +15 (its target is the grown instruction itself,
    // still at 15); case 0 stretches to +18; case 1 and its target both
    // sit at/below the change, so +11 is untouched; the jump stretches
    // from +2 to +3.
    assert_eq!(after.insns[0].ops[0].value, 15);
    assert_eq!(after.insns[0].ops[1].value, 1);
    assert_eq!(after.insns[0].ops[2].value, 18);
    assert_eq!(after.insns[0].ops[3].value, 11);
    assert_eq!(after.insns[1].ops[0].value, 3);
    assert_eq!(addrs(&after), vec![0, 11, 15, 18]);
    assert_targets(&after, 18);
}

#[test]
fn grown_switch_reencodes_and_redecodes() {
    let after = grown(decoded());
    let out = encode_model(&after);
    // Decode-back equality, not encoded-byte identity. Retained
    // length: one operand grew one canonical LEB128 byte (+1).
    assert_eq!(out.len(), switch_over_growth().len() + 1);

    // The re-encoded bytes decode to the same model: targets intact.
    let back = decode(&out, 16);
    assert_eq!(back.insns.len(), 4);
    assert_eq!(back.tail, Vec::<u8>::new());
    assert_eq!(addrs(&back), vec![0, 11, 15, 18]);
    assert_eq!(
        back.insns.iter().map(|i| i.op).collect::<Vec<_>>(),
        vec![0x1b, 0x10, 0x58, 0x47]
    );
    assert_eq!(back.insns[0].ops[0].value, 15);
    assert_eq!(back.insns[0].ops[1].value, 1);
    assert_eq!(back.insns[0].ops[2].value, 18);
    assert_eq!(back.insns[0].ops[3].value, 11);
    assert_eq!(back.insns[1].ops[0].value, 3);
    assert_eq!(back.insns[2].ops[0].value, 0x2000);
    assert_targets(&back, 18);
}
