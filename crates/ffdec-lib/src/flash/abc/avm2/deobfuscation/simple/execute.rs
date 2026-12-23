// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimple.executeInstructions`
//! (symbolic execution folding constant branches;
//! see `super` module doc for deviations).

use std::hash::BuildHasher;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_source_item::GraphSourceItem;

use super::execute_walk::{CodeUnderEdit, ExecutionState, RegisterState, run_execution};
use super::{ExecutionResult, deobfuscate_pop_instruction};

/// Whether `ins` is the inline instruction
/// (structural address + opcode match; module doc).
pub(crate) fn is_inline(inline_ins: Option<&Avm2Instruction>, ins: &Avm2Instruction) -> bool {
    inline_ins.is_some_and(|candidate| {
        candidate.get_address() == ins.get_address()
            && candidate.definition.code == ins.definition.code
    })
}

#[must_use]
pub fn execute_instructions<S: BuildHasher>(
    mut code: CodeUnderEdit<'_>,
    registers: RegisterState<'_, S>,
    abc: &Rc<Abc>,
    start_idx: i32,
    end_idx: i32,
    mut result: Option<&mut ExecutionResult>,
    inline_ins: Option<&Avm2Instruction>,
) -> bool {
    let refs = code.code.get_important_offsets(Some(&*code.body), false);
    let mut state = ExecutionState {
        constants: Avm2ConstantPool::new(abc.clone()),
        refs,
        modified: false,
        instructions_processed: 0,
        idx: start_idx,
        end_idx,
    };
    let mut registers = registers;
    run_execution(
        &mut code,
        &mut registers,
        abc,
        inline_ins,
        &mut result,
        &mut state,
    )
}

/// Outcome of the if-type tail of a step.
pub(crate) enum IfOutcome {
    Ifed,
    Break,
}

/// Taken-branch jump rewrite; `false` stops
/// the walk.
fn rewrite_taken_branch(
    code: &mut CodeUnderEdit<'_>,
    idx: &mut i32,
    ins: &Avm2Instruction,
    stack_count: i32,
    target_addr: i64,
) -> bool {
    // Taken branch: replace with a jump to the
    // target and pop the condition operands.
    // (Java mutates the inserted jump's operand
    // after replaceInstruction; the port computes
    // it beforehand — the jump is 4 bytes and
    // replace keeps the old address.)
    let probe = Avm2Instruction::new_with_code(0, op::Jump, vec![0]);
    let jump_length = i64::from(probe.get_bytes_length());
    let operand = i32::try_from(target_addr - ins.get_address() - jump_length).unwrap_or(0);
    let jump = Avm2Instruction::new_with_code(0, op::Jump, vec![operand]);
    code.code
        .replace_instruction(*idx, jump, Some(&mut *code.body));
    for _ in 0..stack_count {
        let pop = deobfuscate_pop_instruction(ins.get_address());
        code.code
            .insert_instruction_mapped(*idx, pop, true, Some(&mut *code.body));
    }
    let jump_pos = *idx + stack_count;
    let jump_pos_usize = usize::try_from(jump_pos).unwrap_or(usize::MAX);
    let Some(stored_jump) = code.code.code.get(jump_pos_usize).map(Avm2Instruction::dup) else {
        return false;
    };
    match code.code.adr2pos(stored_jump.get_target_address()) {
        Ok(next_idx) => *idx = next_idx,
        Err(_) => return false,
    }
    true
}

/// If-type tail of a step (taken rewrite or
/// fall-through pops).
pub(crate) fn handle_if_type(
    abc: &Rc<Abc>,
    code: &mut CodeUnderEdit<'_>,
    local_data: &mut LocalDataArea,
    idx: &mut i32,
    ins: &Avm2Instruction,
    def_code: i32,
) -> IfOutcome {
    let target_address = ins.get_target_address();
    let Ok(target_idx) = code.code.adr2pos(target_address) else {
        return IfOutcome::Break;
    };
    let target_idx_usize = usize::try_from(target_idx).unwrap_or(usize::MAX);
    let Some(target_ins) = code.code.code.get(target_idx_usize) else {
        return IfOutcome::Break;
    };
    let target_addr = target_ins.get_address();
    let behavior = behavior_for(def_code);
    let stack_delta = behavior.map_or(0, |b| {
        b.stack_push_count(ins, Some(abc)) - b.stack_pop_count(ins, Some(abc))
    });
    let stack_count = -stack_delta;
    if local_data.jump.is_some() {
        if !rewrite_taken_branch(code, idx, ins, stack_count, target_addr) {
            return IfOutcome::Break;
        }
    } else {
        // Fallen through: replace with deobfuscate
        // pops for the condition operands.
        let pop = deobfuscate_pop_instruction(ins.get_address());
        code.code
            .replace_instruction(*idx, pop, Some(&mut *code.body));
        for _ in 1..stack_count {
            let pop = deobfuscate_pop_instruction(ins.get_address());
            code.code
                .insert_instruction_mapped(*idx, pop, true, Some(&mut *code.body));
        }
        *idx += 1;
    }
    IfOutcome::Ifed
}
