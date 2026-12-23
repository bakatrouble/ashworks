// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dup/pop/substitution phases of the
//! simple-old execution walk: free functions over
//! the walk contexts defined in `walk`.

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::item_arena::{alloc_current, must_with_item};
use crate::graph::unit_arena::{must_rc, must_source_rc};
use crate::ir::counters::add_cloned;
use crate::ir::simplify::simplify;

use super::super::ir_walk::{convert_stack_item, static_ir_cached};
use super::super::{is_get_local, is_set_local, make_push, register_id};
use super::helpers::{contains_inline, pop_instruction};
use super::walk::{CodeUnderEdit, ExecutionCursor, RegisterTracking, TranslationState, WalkInputs};

/// Outcome of the second static-getlocal check.
pub(super) enum SecondGet {
    Proceed,
    Break,
    Return,
}

/// Inline setlocal static-register recording.
pub(super) fn inline_substitute(
    code: &mut CodeUnderEdit<'_, '_>,
    registers: &mut RegisterTracking<'_>,
    translation: &mut TranslationState,
    cursor: &mut ExecutionCursor,
    inputs: &WalkInputs<'_>,
    ins: &Avm2Instruction,
    def_code: i32,
) {
    if !contains_inline(inputs.inline_ins, ins) || !is_set_local(def_code) {
        return;
    }
    let idx_usize = usize::try_from(cursor.idx).unwrap_or(usize::MAX);
    let prev_code = idx_usize
        .checked_sub(1)
        .and_then(|pos| code.replacements.code_ref().code.get(pos))
        .map(|prev| prev.definition.code);
    let dup_ok = prev_code == Some(op::Dup) && !inputs.jump_targets.contains(&(cursor.idx - 2));
    let plain_ok = !inputs.jump_targets.contains(&(cursor.idx - 1));
    if dup_ok || plain_ok {
        let reg_id = register_id(ins);
        if let Some(value) = registers.registers.get_id(reg_id) {
            let not_coerced = must_with_item(value, |item| item.get_not_coerced(value));
            // Record conversion once here; every
            // later substitution shares this IR.
            let ir = convert_stack_item(
                &mut translation.stack,
                &registers.local_data.shared,
                &registers.local_data.state,
                not_coerced,
            );
            registers.static_reg_ir.insert(reg_id, ir);
            registers.static_regs.insert(reg_id, not_coerced);
        }
        if let Some(pop) = pop_instruction(ins.get_address()) {
            code.replacements.put(idx_usize, pop);
        }
        cursor.min_changed_ip = cursor.min_changed_ip.min(cursor.idx);
        if !code.replacements.batch_branches() {
            code.important_offsets.take();
        }
    }
}

/// First static-getlocal substitution; `false`
/// stops the walk (rewrites `ins` in place).
pub(super) fn static_getlocal_first(
    code: &mut CodeUnderEdit<'_, '_>,
    registers: &mut RegisterTracking<'_>,
    translation: &mut TranslationState,
    cursor: &mut ExecutionCursor,
    inputs: &WalkInputs<'_>,
    ins: &mut Avm2Instruction,
    def_code: i32,
) -> bool {
    if !is_get_local(def_code) {
        return true;
    }
    let idx_usize = usize::try_from(cursor.idx).unwrap_or(usize::MAX);
    let reg_id = register_id(ins);
    let allowed = translation
        .guard
        .allowed(code.replacements.code_ref(), reg_id, idx_usize);
    if let Some(static_value) = registers.static_regs.get(&reg_id).filter(|_| allowed) {
        if translation.stack.is_empty() {
            return false;
        }
        let _ = translation.stack.pop_entry_and_ir();
        let Some(pushins) = make_push(inputs.abc, *static_value) else {
            return false;
        };
        code.replacements.put(idx_usize, pushins.dup());
        cursor.min_changed_ip = cursor.min_changed_ip.min(cursor.idx);
        let ir = static_ir_cached(
            &mut translation.stack,
            &registers.local_data.shared,
            &registers.local_data.state,
            reg_id,
            *static_value,
            registers.static_reg_ir,
        );
        add_cloned(1);
        translation.stack.push_ir(*static_value, ir);
        *ins = pushins;
        if !code.replacements.batch_branches() {
            code.important_offsets.take();
        }
    }
    true
}

/// Ok-code check (with the empty-array
/// GetProperty exception).
pub(super) fn ok_check(translation: &mut TranslationState, def_code: i32) -> bool {
    let mut ok = super::super::branch::is_ok_code(def_code);
    if def_code == op::GetProperty {
        ok = false;
        if let Some(avi) = translation
            .stack
            .peek_rc()
            .as_ref()
            .and_then(|item| item.as_item::<GetPropertyAvm2Item>())
            && let Some(array) = must_rc(avi.object).as_item::<NewArrayAvm2Item>()
            && array.values.is_empty()
        {
            translation.stack.pop();
            translation
                .stack
                .push(alloc_current(Box::new(UndefinedAvm2Item::new(None, None))));
            ok = true;
        }
    }
    ok
}

/// Second static-getlocal check.
pub(super) fn static_getlocal_second(
    code: &mut CodeUnderEdit<'_, '_>,
    registers: &mut RegisterTracking<'_>,
    translation: &mut TranslationState,
    idx: i32,
    ins: &Avm2Instruction,
    def_code: i32,
) -> SecondGet {
    if !is_get_local(def_code) {
        return SecondGet::Proceed;
    }
    let idx_usize = usize::try_from(idx).unwrap_or(usize::MAX);
    let reg_id = register_id(ins);
    let allowed = translation
        .guard
        .allowed(code.replacements.code_ref(), reg_id, idx_usize);
    if let Some(static_value) = registers.static_regs.get(&reg_id).filter(|_| allowed) {
        if translation.stack.is_empty() {
            return SecondGet::Return;
        }
        let _ = translation.stack.pop_entry_and_ir();
        let ir = static_ir_cached(
            &mut translation.stack,
            &registers.local_data.shared,
            &registers.local_data.state,
            reg_id,
            *static_value,
            registers.static_reg_ir,
        );
        add_cloned(1);
        translation.stack.push_ir(*static_value, ir);
        SecondGet::Proceed
    } else if reg_id > 0 {
        SecondGet::Break
    } else {
        SecondGet::Proceed
    }
}

/// Dup-top simplification.
pub(super) fn dup_top(
    registers: &RegisterTracking<'_>,
    translation: &mut TranslationState,
    def_code: i32,
) {
    if def_code == op::Dup
        && let Some((top, top_ir)) = translation.stack.pop_entry_and_ir()
    {
        let top_rc = must_rc(top);
        let simplified = top_rc.simplify("", top);
        // IR twin: simplify the recorded IR (shared,
        // no tree clone), converting on demand only
        // when the entry carried none.
        let simplified_ir = match top_ir {
            Some(ir) => simplify(&ir, "", &mut translation.stack.ir_eval),
            None => convert_stack_item(
                &mut translation.stack,
                &registers.local_data.shared,
                &registers.local_data.state,
                simplified,
            ),
        };
        translation.stack.push_ir(simplified, simplified_ir);
    }
}

/// Pop-of-newfunction removal; `true` when the
/// step continues at the shifted index.
pub(super) fn pop_new_function(
    code: &mut CodeUnderEdit<'_, '_>,
    translation: &mut TranslationState,
    cursor: &mut ExecutionCursor,
    ins: &Avm2Instruction,
    def_code: i32,
) -> bool {
    if def_code != op::Pop || translation.stack.is_empty() {
        return false;
    }
    let is_new_function = translation
        .stack
        .peek_rc()
        .as_ref()
        .and_then(|item| item.as_item::<NewFunctionAvm2Item>())
        .is_some();
    if !is_new_function {
        return false;
    }
    code.replacements.flush(&mut *code.body);
    translation.body_rc = Rc::new(code.body.clone());
    let idx_usize = usize::try_from(cursor.idx).unwrap_or(usize::MAX);
    let fins_address = translation
        .stack
        .peek_rc()
        .as_ref()
        .and_then(|item| item.get_src())
        .map(|src| must_source_rc(src).get_address());
    let mut fidx_removed: Option<usize> = None;
    if let Some(address) = fins_address
        && let Some(fidx) = code
            .replacements
            .code_ref()
            .code
            .iter()
            .position(|candidate| {
                candidate.get_address() == address && candidate.definition.code == op::NewFunction
            })
    {
        code.replacements
            .code_ref_mut()
            .remove_instruction(i32::try_from(fidx).unwrap_or(-1), Some(&mut *code.body));
        fidx_removed = Some(fidx);
        cursor.min_changed_ip = cursor
            .min_changed_ip
            .min(i32::try_from(fidx).unwrap_or(i32::MAX));
    }
    let pop_address = ins.get_address();
    let pop_code = ins.definition.code;
    if let Some(nidx) = code
        .replacements
        .code_ref()
        .code
        .iter()
        .position(|candidate| {
            candidate.get_address() == pop_address && candidate.definition.code == pop_code
        })
    {
        code.replacements
            .code_ref_mut()
            .remove_instruction(i32::try_from(nidx).unwrap_or(-1), Some(&mut *code.body));
        cursor.min_changed_ip = cursor
            .min_changed_ip
            .min(i32::try_from(nidx).unwrap_or(i32::MAX));
    }
    // Java continues at indexOf(nins):
    // the instruction after the removed
    // pop, shifted by the newfunction
    // removal when it preceded the pop.
    let removed_before = usize::from(fidx_removed.is_some_and(|fidx| fidx < idx_usize));
    cursor.idx =
        i32::try_from(idx_usize).unwrap_or(i32::MAX) - i32::try_from(removed_before).unwrap_or(0);
    if cursor.idx < 0 {
        cursor.idx = 0;
    }
    code.important_offsets.take();
    code.replacements.invalidate_control_flow();
    cursor.path_invalidated = true;
    true
}
