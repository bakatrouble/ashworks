// SPDX-License-Identifier: LGPL-3.0-or-later
//! read-only obfuscation counters in
//! `ffdec check` — body-level pattern flags over
//! synthetic instruction streams plus JSON presence
//! on the check fixtures.

use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions as op;

fn ins(address: i64, code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(address, code, operands)
}

#[test]
fn dup_binop_run_threshold() {
    // Three consecutive dup+add pairs flag the body.
    let three = vec![
        ins(0, op::Dup, vec![]),
        ins(1, op::Add, vec![]),
        ins(2, op::Dup, vec![]),
        ins(3, op::Add, vec![]),
        ins(4, op::Dup, vec![]),
        ins(5, op::Add, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&three).dupbinop,
        1
    );
    // Two pairs stay below the threshold.
    let two = vec![
        ins(0, op::Dup, vec![]),
        ins(1, op::Add, vec![]),
        ins(2, op::Dup, vec![]),
        ins(3, op::Add, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&two).dupbinop,
        0
    );
    // A dup+non-binop breaks the run.
    let broken = vec![
        ins(0, op::Dup, vec![]),
        ins(1, op::Add, vec![]),
        ins(2, op::Dup, vec![]),
        ins(3, op::Pop, vec![]),
        ins(4, op::Dup, vec![]),
        ins(5, op::Add, vec![]),
        ins(6, op::Dup, vec![]),
        ins(7, op::Add, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&broken).dupbinop,
        0
    );
}

#[test]
fn constcond_needs_constant_predecessor() {
    let opaque = vec![ins(0, op::PushTrue, vec![]), ins(1, op::IfFalse, vec![8])];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&opaque).constcond,
        1
    );
    let real = vec![ins(0, op::GetLocal0, vec![]), ins(1, op::IfFalse, vec![8])];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&real).constcond,
        0
    );
}

#[test]
fn simplify_proxy_needs_two_constant_operands() {
    let foldable = vec![
        ins(0, op::PushByte, vec![1]),
        ins(2, op::PushByte, vec![2]),
        ins(4, op::Add, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&foldable).simplify_diff,
        1
    );
    let mixed = vec![
        ins(0, op::GetLocal0, vec![]),
        ins(1, op::PushByte, vec![2]),
        ins(3, op::Add, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&mixed).simplify_diff,
        0
    );
}

#[test]
fn junkjump_fallthrough_and_unreachable() {
    // Jump operand 0 targets the next instruction.
    let fallthrough = vec![ins(0, op::Jump, vec![0]), ins(4, op::ReturnVoid, vec![])];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&fallthrough).junkjump,
        1
    );
    // Code after an unconditional jump that nobody
    // targets is unreachable.
    let dead = vec![
        ins(0, op::Jump, vec![8]),
        ins(4, op::PushByte, vec![1]),
        ins(6, op::ReturnVoid, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&dead).junkjump,
        1
    );
    // A plain straight-line body has no junk jumps.
    let clean = vec![
        ins(0, op::PushByte, vec![1]),
        ins(2, op::ReturnValue, vec![]),
    ];
    assert_eq!(
        ash_decompiler::obfuscation::scan_obfuscation_patterns(&clean).junkjump,
        0
    );
}
