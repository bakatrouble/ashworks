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
use crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps_with_ref;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;
use crate::helpers::reference::Reference;
use crate::ir::eval::eval_const;
use crate::ir::eval::is_compile_time;
use crate::ir::eval::result_as_boolean;
use crate::ir::query::has_side_effect;

pub(super) enum BranchOutcome {
    FoldedReturn,
    EagerChanged(i32),
}

/// Arguments for [`handle_branch`].
pub(super) struct HandleBranchArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9> {
    pub replacements: &'a2 mut InstructionReplacements<'a1>,
    pub important_offsets: &'a3 mut Option<HashSet<i64>>,
    pub body: &'a4 mut MethodBody,
    pub abc: &'a5 Rc<Abc>,
    pub stack: &'a6 mut TranslateStack,
    pub local_data: &'a7 LocalData,
    pub ins: &'a8 Avm2Instruction,
    pub idx: i32,
    pub execution_start: i32,
    pub linear_execution: bool,
    pub path_invalidated: bool,
    pub execution_path: &'a9 [i32],
}

#[must_use]
pub(super) fn handle_branch(
    mut args: HandleBranchArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> BranchOutcome {
    let idx_usize = usize::try_from(args.idx).unwrap_or(usize::MAX);
    let branch_address = args.replacements.code_ref().pos2adr(args.idx);
    if args.important_offsets.is_none() {
        *args.important_offsets = Some(
            args.replacements
                .code_ref()
                .get_important_offsets(Some(args.body), false),
        );
    }
    if args.path_invalidated {
        return BranchOutcome::FoldedReturn;
    }
    if branch_path_folded(&mut args, branch_address) {
        return BranchOutcome::FoldedReturn;
    }
    let HandleBranchArgs {
        replacements,
        important_offsets,
        body,
        abc,
        stack,
        local_data,
        ins,
        idx,
        ..
    } = args;
    if stack.is_empty() {
        return BranchOutcome::FoldedReturn;
    }
    let Some((top, top_ir)) = stack.pop_entry_impl() else {
        return BranchOutcome::FoldedReturn;
    };
    let top_ir =
        top_ir.unwrap_or_else(|| super::ir_walk::convert_stack_item(stack, local_data, top));
    let (res, address) = if ins.definition.code == op::LookupSwitch {
        match branch_switch_address(ins, &top_ir, &mut *stack) {
            Some(pair) => pair,
            None => return BranchOutcome::FoldedReturn,
        }
    } else {
        (
            result_as_boolean(&top_ir, &mut stack.ir_eval),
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
        let tar_ins = replacements.code_ref().code[usize::try_from(nidx).unwrap_or(0)].dup();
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

/// LookupSwitch target resolution of [`handle_branch`].
#[expect(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "lookupswitch index conversion truncates toward zero; integral check is exact"
)]
fn branch_switch_address(
    ins: &Avm2Instruction,
    top_ir: &crate::ir::ExprRef,
    stack: &mut TranslateStack,
) -> Option<(bool, i64)> {
    if !is_compile_time(top_ir) || has_side_effect(top_ir) {
        return None;
    }
    let Some(EcmaValue::Number(number)) = eval_const(top_ir, &mut stack.ir_eval) else {
        return None;
    };
    let index = number as i32;
    if number != f64::from(index) {
        return None;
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
    Some((true, ins.get_address() + i64::from(offset)))
}

/// Path-fold gate of [`handle_branch`].
fn branch_path_folded(
    args: &mut HandleBranchArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
    branch_address: i64,
) -> bool {
    let Some(offsets) = args.important_offsets.as_ref() else {
        return true;
    };
    if args.linear_execution {
        if offsets.contains(&branch_address) {
            return true;
        }
        for ip in (args.execution_start + 1)..args.idx {
            let Some(target_ins) = args
                .replacements
                .code_ref()
                .code
                .get(usize::try_from(ip).unwrap_or(usize::MAX))
            else {
                continue;
            };
            if offsets.contains(&target_ins.get_address()) {
                return true;
            }
        }
        false
    } else {
        let predecessors = args.replacements.get_predecessors(args.body);
        for ip in 1..args.execution_path.len() {
            let current = args.execution_path[ip];
            let previous = args.execution_path[ip - 1];
            let incoming = predecessors.get(&current);
            if incoming.is_none_or(|list| list.len() != 1 || list[0] != previous) {
                return true;
            }
        }
        false
    }
}

fn eager_cleanup(
    replacements: &mut InstructionReplacements<'_>,
    body: &mut MethodBody,
    min_changed_ip: &mut i32,
) {
    let reference = Reference::new(-1);
    replacements
        .code_ref_mut()
        .remove_dead_code_ref(body, &reference);
    if reference.get_val() != -1 && reference.get_val() < *min_changed_ip {
        *min_changed_ip = reference.get_val();
    }
    reference.set_val(-1);
    remove_zero_jumps_with_ref(replacements.code_ref_mut(), body, &reference);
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
        || is_if_type(code)
}
