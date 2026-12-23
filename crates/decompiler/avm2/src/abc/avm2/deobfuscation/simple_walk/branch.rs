// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch folding of
//! `AVM2DeobfuscatorSimpleOld.executeInstructions`
//! (split for the layout limit).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::abc::avm2::instructions::avm2_instructions as op;
use crate::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_graph::eval_value::EcmaValue;
use ffdec_graph::graph_source_item::GraphSourceItem;
use ffdec_graph::model::local_data::LocalDataParts;
use ffdec_graph::translate_stack::TranslateStack;

use super::execute::pop_instruction;
use super::is_get_local;
use super::replacements::InstructionReplacements;
use crate::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps_with_ref;
use crate::abc::avm2::instructions::if_type_ins::is_if_type;
use ffdec_graph::ir::eval::eval_const;
use ffdec_graph::ir::eval::is_compile_time;
use ffdec_graph::ir::eval::result_as_boolean;
use ffdec_graph::ir::query::has_side_effect;
use ffdec_swf::helpers::reference::Reference;
use ffdec_swf::numconv::{exact_eq, sat_i32};

pub(super) enum BranchOutcome {
    FoldedReturn,
    EagerChanged(i32),
}

/// Read-only inputs of [`handle_branch`].
pub(super) struct HandleBranchInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub local_data: &'a LocalDataParts,
    pub ins: &'a Avm2Instruction,
    pub idx: i32,
    pub execution_start: i32,
    pub linear_execution: bool,
    pub path_invalidated: bool,
    pub execution_path: &'a [i32],
}

/// Mutable outputs of [`handle_branch`].
pub(super) struct HandleBranchOutputs<'a, 'b> {
    pub replacements: &'a mut InstructionReplacements<'b>,
    pub important_offsets: &'a mut Option<HashSet<i64>>,
    pub body: &'a mut MethodBody,
}

#[must_use]
pub(super) fn handle_branch(
    stack: &mut TranslateStack,
    inputs: &HandleBranchInputs<'_>,
    outputs: &mut HandleBranchOutputs<'_, '_>,
) -> BranchOutcome {
    let idx_usize = usize::try_from(inputs.idx).unwrap_or(usize::MAX);
    let branch_address = outputs.replacements.code_ref().pos2adr(inputs.idx);
    if outputs.important_offsets.is_none() {
        *outputs.important_offsets = Some(
            outputs
                .replacements
                .code_ref()
                .get_important_offsets(Some(&*outputs.body), false),
        );
    }
    if inputs.path_invalidated {
        return BranchOutcome::FoldedReturn;
    }
    if branch_path_folded(inputs, outputs, branch_address) {
        return BranchOutcome::FoldedReturn;
    }
    let abc = inputs.abc;
    let local_data = inputs.local_data;
    let ins = inputs.ins;
    let idx = inputs.idx;
    let replacements = &mut *outputs.replacements;
    let important_offsets = &mut *outputs.important_offsets;
    let body = &mut *outputs.body;
    if stack.is_empty() {
        return BranchOutcome::FoldedReturn;
    }
    let Some((top, top_ir)) = stack.pop_entry_and_ir() else {
        return BranchOutcome::FoldedReturn;
    };
    let top_ir = top_ir.unwrap_or_else(|| {
        super::ir_walk::convert_stack_item(stack, &local_data.shared, &local_data.state, top)
    });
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
fn branch_switch_address(
    ins: &Avm2Instruction,
    top_ir: &ffdec_graph::ir::ExprRef,
    stack: &mut TranslateStack,
) -> Option<(bool, i64)> {
    if !is_compile_time(top_ir) || has_side_effect(top_ir) {
        return None;
    }
    let Some(EcmaValue::Number(number)) = eval_const(top_ir, &mut stack.ir_eval) else {
        return None;
    };
    let index = sat_i32(number);
    if !exact_eq(number, f64::from(index)) {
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
    inputs: &HandleBranchInputs<'_>,
    outputs: &mut HandleBranchOutputs<'_, '_>,
    branch_address: i64,
) -> bool {
    let important_offsets = &*outputs.important_offsets;
    let Some(offsets) = important_offsets.as_ref() else {
        return true;
    };
    if inputs.linear_execution {
        if offsets.contains(&branch_address) {
            return true;
        }
        for ip in (inputs.execution_start + 1)..inputs.idx {
            let Some(target_ins) = outputs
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
        let predecessors = outputs.replacements.get_predecessors(&*outputs.body);
        for ip in 1..inputs.execution_path.len() {
            let current = inputs.execution_path[ip];
            let previous = inputs.execution_path[ip - 1];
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
