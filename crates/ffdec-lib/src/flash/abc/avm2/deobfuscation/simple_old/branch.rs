// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch folding of
//! `AVM2DeobfuscatorSimpleOld.executeInstructions`
//! (split for the layout limit).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;

use super::execute::pop_instruction;
use super::is_get_local;
use super::replacements::InstructionReplacements;

#[expect(
    dead_code,
    reason = "Continue variant reserved for the eager path shape"
)]
pub(super) enum BranchOutcome {
    FoldedReturn,
    EagerChanged(i32),
    Continue(i32),
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "Java branch block arity mirrors the upstream signature; the Java block ports section-by-section; Java intValue truncates"
)]
pub(super) fn handle_branch(
    replacements: &mut InstructionReplacements<'_>,
    important_offsets: &mut Option<HashSet<i64>>,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    stack: &mut TranslateStack,
    local_data: &LocalData,
    ins: &Avm2Instruction,
    idx: i32,
    execution_start: i32,
    linear_execution: bool,
    path_invalidated: bool,
    execution_path: &[i32],
) -> BranchOutcome {
    let idx_usize = usize::try_from(idx).unwrap_or(usize::MAX);
    let branch_address = replacements.code_ref().pos2adr(idx);
    if important_offsets.is_none() {
        *important_offsets = Some(
            replacements
                .code_ref()
                .get_important_offsets(Some(body), false),
        );
    }
    let Some(offsets) = important_offsets.as_ref() else {
        return BranchOutcome::FoldedReturn;
    };
    if path_invalidated {
        return BranchOutcome::FoldedReturn;
    }
    if linear_execution {
        if offsets.contains(&branch_address) {
            return BranchOutcome::FoldedReturn;
        }
        for ip in (execution_start + 1)..idx {
            let Some(target_ins) = replacements
                .code_ref()
                .code
                .get(usize::try_from(ip).unwrap_or(usize::MAX))
            else {
                continue;
            };
            if offsets.contains(&target_ins.get_address()) {
                return BranchOutcome::FoldedReturn;
            }
        }
    } else {
        let predecessors = replacements.get_predecessors(body);
        for ip in 1..execution_path.len() {
            let current = execution_path[ip];
            let previous = execution_path[ip - 1];
            let incoming = predecessors.get(&current);
            if incoming.is_none_or(|list| list.len() != 1 || list[0] != previous) {
                return BranchOutcome::FoldedReturn;
            }
        }
    }
    if stack.is_empty() {
        return BranchOutcome::FoldedReturn;
    }
    let Some((top, top_ir)) = stack.pop_entry_impl() else {
        return BranchOutcome::FoldedReturn;
    };
    let top_ir = top_ir.unwrap_or_else(|| {
        super::ir_walk::convert_stack_item(
            stack,
            local_data,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(top)),
        )
    });
    let (res, address) = if ins.definition.code == op::LookupSwitch {
        if !crate::ir::eval::is_compile_time(&top_ir) || crate::ir::query::has_side_effect(&top_ir)
        {
            return BranchOutcome::FoldedReturn;
        }
        let Some(EcmaValue::Number(number)) =
            crate::ir::eval::eval_const(&top_ir, &mut stack.ir_eval)
        else {
            return BranchOutcome::FoldedReturn;
        };
        let index = number as i32;
        if number != f64::from(index) {
            return BranchOutcome::FoldedReturn;
        }
        let case_count = ins.operands.get(1).copied().unwrap_or(0);
        let offset = if index >= 0 && index <= case_count {
            ins.operands
                .get(usize::try_from(index).unwrap_or(0) + 2)
                .copied()
                .unwrap_or(0)
        } else {
            ins.operands.first().copied().unwrap_or(0)
        };
        (true, ins.get_address() + i64::from(offset))
    } else {
        (
            crate::ir::eval::result_as_boolean(&top_ir, &mut stack.ir_eval),
            ins.get_target_address(),
        )
    };
    let Ok(nidx) = replacements.code_ref().adr2pos_nearest(address, true) else {
        return BranchOutcome::FoldedReturn;
    };
    let behavior = behavior_for(ins.definition.code);
    let stack_count = behavior.map_or(1, |b| {
        b.stack_pop_count(ins, Some(abc)) - b.stack_push_count(ins, Some(abc))
    });

    if replacements.batch_branches() {
        replacements.fold_branch(idx_usize, if res { nidx } else { -1 }, stack_count);
        return BranchOutcome::FoldedReturn;
    }

    let mut min_changed = idx;
    if res {
        let tar_ins = replacements.code_ref().code[usize::try_from(nidx).unwrap_or(0)].clone();
        let jump_address = ins.get_address();
        let jump_len =
            i64::from(Avm2Instruction::new_with_code(0, op::Jump, vec![0]).get_bytes_length());
        let operand =
            i32::try_from(tar_ins.get_address() - jump_address - jump_len).unwrap_or(i32::MAX);
        let jump_ins = Avm2Instruction::new_with_code(0, op::Jump, vec![operand]);
        replacements
            .code_ref_mut()
            .replace_instruction(idx, jump_ins, Some(body));
        for _ in 0..stack_count {
            if let Some(pop) = pop_instruction(ins.get_address()) {
                replacements
                    .code_ref_mut()
                    .insert_instruction_mapped(idx, pop, true, Some(body));
            }
        }
        eager_cleanup(replacements, body, &mut min_changed);
        important_offsets.take();
        replacements.invalidate_control_flow();
        return BranchOutcome::EagerChanged(min_changed);
    }
    if let Some(pop) = pop_instruction(ins.get_address()) {
        replacements
            .code_ref_mut()
            .replace_instruction(idx, pop, Some(body));
    }
    for _ in 1..stack_count {
        if let Some(pop) = pop_instruction(ins.get_address()) {
            replacements
                .code_ref_mut()
                .insert_instruction_mapped(idx, pop, true, Some(body));
        }
    }
    eager_cleanup(replacements, body, &mut min_changed);
    important_offsets.take();
    replacements.invalidate_control_flow();
    BranchOutcome::EagerChanged(min_changed)
}

fn eager_cleanup(
    replacements: &mut InstructionReplacements<'_>,
    body: &mut MethodBody,
    min_changed_ip: &mut i32,
) {
    let reference = crate::helpers::reference::Reference::new(-1);
    replacements
        .code_ref_mut()
        .remove_dead_code_ref(body, &reference);
    if reference.get_val() != -1 && reference.get_val() < *min_changed_ip {
        *min_changed_ip = reference.get_val();
    }
    reference.set_val(-1);
    crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps_with_ref(
        replacements.code_ref_mut(),
        body,
        &reference,
    );
    if reference.get_val() != -1 && reference.get_val() < *min_changed_ip {
        *min_changed_ip = reference.get_val();
    }
}

pub(super) fn is_ok_code(code: i32) -> bool {
    matches!(
        code,
        op::PushByte
            | op::PushShort
            | op::PushInt
            | op::PushDouble
            | op::PushString
            | op::PushNull
            | op::PushUndefined
            | op::PushFalse
            | op::PushTrue
            | op::Dup
            | op::Swap
            | op::Add
            | op::AddI
            | op::Subtract
            | op::SubtractI
            | op::Modulo
            | op::Multiply
            | op::MultiplyI
            | op::Divide
            | op::BitAnd
            | op::BitXor
            | op::BitOr
            | op::LShift
            | op::RShift
            | op::URShift
            | op::Equals
            | op::Not
            | op::Negate
            | op::NegateI
            | op::Increment
            | op::IncrementI
            | op::Decrement
            | op::DecrementI
            | op::LookupSwitch
            | op::Jump
            | op::LessEquals
            | op::GreaterEquals
            | op::GreaterThan
            | op::LessThan
            | op::BitNot
            | op::StrictEquals
            | op::Pop
            | op::NewFunction
            | op::NewArray
            | op::NewObject
            | op::GetProperty
            | op::Coerce
            | op::CoerceA
            | op::CoerceO
            | op::CoerceB
            | op::CoerceI
            | op::CoerceD
            | op::CoerceS
            | op::ConvertS
            | op::ConvertI
            | op::ConvertU
            | op::ConvertD
            | op::ConvertB
            | op::Construct
            | op::Call
            | op::TypeOf
            | op::DebugLine
            | op::DebugFile
            | op::Debug
            | op::Nop
    ) || is_get_local(code)
        || crate::flash::abc::avm2::instructions::if_type_ins::is_if_type(code)
}
