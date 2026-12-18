// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimpleOld.executeInstructions`
//! (symbolic execution folding constant
//! branches; see `super` module doc).
//!
//! Documented deviation (FLEX-256): the
//! static-register substitution carries a
//! conservative reassignment guard (see
//! `inline_setlocal_pos` below); Java relies
//! on its walks breaking earlier.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;

use super::replacements::InstructionReplacements;
use super::{
    ResettableLocalRegs, is_get_local, is_set_local, make_push, register_id, required_pops,
};

const EXECUTION_LIMIT: i32 = 30000;

pub(super) fn result_as_boolean(item: &dyn GraphTargetItem) -> bool {
    // Java AVM2DeobfuscatorSimpleOld calls
    // top.getResultAsBoolean() (:839); the trait hook
    // carries the base EcmaScript.toBoolean semantics
    // plus the Class/This constant-true overrides
    // (6e-104).
    item.get_result_as_boolean()
}

fn pop_definition()
-> Option<crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition> {
    crate::flash::abc::avm2::instructions::instruction_set_at(op::Pop).cloned()
}

pub(super) fn pop_instruction(address: i64) -> Option<Avm2Instruction> {
    Some(Avm2Instruction::new(address, pop_definition()?, Vec::new()))
}

fn contains_inline(inline_ins: &[Avm2Instruction], ins: &Avm2Instruction) -> bool {
    inline_ins.iter().any(|candidate| {
        candidate.get_address() == ins.get_address()
            && candidate.definition.code == ins.definition.code
    })
}

#[allow(
    clippy::too_many_arguments,
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::implicit_hasher,
    reason = "Java executeInstructions arity mirrors the upstream signature; the Java method ports branch-by-branch; Java maps are the port HashMap"
)]
pub fn execute_instructions(
    replacements: &mut InstructionReplacements<'_>,
    important_offsets: &mut Option<HashSet<i64>>,
    static_regs: &mut HashMap<i32, Box<dyn GraphTargetItem>>,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    local_data: &mut LocalData,
    registers: &mut ResettableLocalRegs,
    start: usize,
    code_rc: &Rc<Avm2Code>,
    inline_ins: &[Avm2Instruction],
    jump_targets: &[i32],
    is_static: bool,
    script_index: i32,
    class_index: i32,
) -> (bool, i32) {
    let _ = script_index;
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    let mut stack = TranslateStack::new(Some(String::new()));
    let mut local_reg_types: HashMap<i32, Box<dyn GraphTargetItem>> = HashMap::new();
    let mut local_reg_assignment_ips: HashMap<i32, i32> = HashMap::new();
    let mut scope_stack = ScopeStack::new(true);
    let mut local_scope_stack = ScopeStack::new(true);
    let mut max_temp_index: i32 = 0;
    let set_local_pos_to_get_local_pos: Rc<std::cell::RefCell<HashMap<i32, HashSet<i32>>>> =
        Rc::new(std::cell::RefCell::new(HashMap::new()));
    let bottom_set_locals: Rc<std::cell::RefCell<Vec<usize>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));

    // FLEX-256 port guard (documented deviation):
    // Java relies on its execution walks breaking
    // before stale static registers are reused;
    // the port walks reach further (static
    // `required_pops` vs Java `getStackPopCount
    // (localData)`), substituting a register value
    // across an intervening reassignment (SDT
    // `Her.updateElements_l`: `_loc8_` init 0
    // substituted past `_loc8_ = <unknown>`).
    // Conservative correction: a getlocal is only
    // substituted from the inline setlocal when no
    // other setlocal to the same register sits
    // between them in code order. Skipping only
    // loses an optimization; semantics preserved.
    let inline_setlocal_pos: HashMap<i32, usize> = inline_ins
        .iter()
        .filter(|candidate| is_set_local(candidate.definition.code))
        .filter_map(|candidate| {
            replacements
                .code_ref()
                .code
                .iter()
                .position(|ins| {
                    ins.get_address() == candidate.get_address()
                        && ins.definition.code == candidate.definition.code
                })
                .map(|pos| (register_id(candidate), pos))
        })
        .collect();
    let substitution_allowed = |reg: i32, at: usize, replacements: &InstructionReplacements<'_>| {
        let Some(&ipos) = inline_setlocal_pos.get(&reg) else {
            return true;
        };
        if at <= ipos {
            return false;
        }
        replacements
            .code_ref()
            .code
            .get(ipos + 1..at)
            .is_some_and(|range| {
                !range
                    .iter()
                    .any(|ins| is_set_local(ins.definition.code) && register_id(ins) == reg)
            })
    };

    let execution_start = i32::try_from(start).unwrap_or(i32::MAX);
    let mut idx = execution_start;
    let mut instructions_processed = 0_i32;
    let mut linear_execution = true;
    let mut execution_path: Vec<i32> = Vec::new();
    let mut path_invalidated = false;
    let mut min_changed_ip = i32::MAX;

    loop {
        let code_len = i32::try_from(replacements.code_ref().code.len()).unwrap_or(i32::MAX);
        if idx > code_len - 1 || idx < 0 {
            break;
        }
        if instructions_processed > EXECUTION_LIMIT {
            break;
        }
        let idx_usize = usize::try_from(idx).unwrap_or(usize::MAX);
        if replacements.has_branch(idx_usize) {
            break;
        }
        execution_path.push(idx);
        let mut ins = replacements.get(idx_usize);
        let def_code = ins.definition.code;
        let is_if_or_switch =
            crate::flash::abc::avm2::instructions::if_type_ins::is_if_type(def_code)
                || def_code == op::LookupSwitch;
        if !replacements.batch_branches() && is_if_or_switch {
            replacements.flush(body);
            ins = replacements.get(idx_usize);
        }

        if def_code == op::Dup
            && let Some(top) = stack.pop()
        {
            let simplified = top.simplify("");
            stack.push(simplified);
        }

        if def_code == op::Pop && !stack.is_empty() {
            let is_new_function = stack
                .peek()
                .and_then(|item| item.as_any().downcast_ref::<NewFunctionAvm2Item>())
                .is_some();
            if is_new_function {
                replacements.flush(body);
                let fins_address = stack
                    .peek()
                    .and_then(crate::graph::graph_target_item::GraphTargetItem::get_src)
                    .map(|src| src.get_address());
                let mut fidx_removed: Option<usize> = None;
                if let Some(address) = fins_address
                    && let Some(fidx) = replacements.code_ref().code.iter().position(|candidate| {
                        candidate.get_address() == address
                            && candidate.definition.code == op::NewFunction
                    })
                {
                    replacements
                        .code_ref_mut()
                        .remove_instruction(i32::try_from(fidx).unwrap_or(-1), Some(body));
                    fidx_removed = Some(fidx);
                    min_changed_ip = min_changed_ip.min(i32::try_from(fidx).unwrap_or(i32::MAX));
                }
                let pop_address = ins.get_address();
                let pop_code = ins.definition.code;
                if let Some(nidx) = replacements.code_ref().code.iter().position(|candidate| {
                    candidate.get_address() == pop_address && candidate.definition.code == pop_code
                }) {
                    replacements
                        .code_ref_mut()
                        .remove_instruction(i32::try_from(nidx).unwrap_or(-1), Some(body));
                    min_changed_ip = min_changed_ip.min(i32::try_from(nidx).unwrap_or(i32::MAX));
                }
                // Java continues at indexOf(nins):
                // the instruction after the removed
                // pop, shifted by the newfunction
                // removal when it preceded the pop.
                let removed_before = usize::from(fidx_removed.is_some_and(|fidx| fidx < idx_usize));
                idx = i32::try_from(idx_usize).unwrap_or(i32::MAX)
                    - i32::try_from(removed_before).unwrap_or(0);
                if idx < 0 {
                    idx = 0;
                }
                important_offsets.take();
                replacements.invalidate_control_flow();
                path_invalidated = true;
                continue;
            }
        }

        let required = required_pops(&ins, Some(abc));
        if i32::try_from(stack.size()).unwrap_or(i32::MAX) < required {
            return (false, -1);
        }
        {
            let taken = stack.take_connected_output().unwrap_or_default();
            let mut combined = taken;
            combined.append(&mut output);
            stack.set_connected_output(0, combined, None);
        }
        {
            let mut ctx = InsTranslateCtx {
                local_data,
                stack: &mut stack,
                ins: Rc::new(ins.clone()),
                output: &mut output,
                path: "",
                line_start_instruction: None,
                local_regs: registers.map_mut(),
                local_reg_types: &mut local_reg_types,
                scope_stack: &mut scope_stack,
                local_scope_stack: &mut local_scope_stack,
                method_body: Some(Rc::new(body.clone())),
                is_static,
                ip: idx,
                max_temp_index: &mut max_temp_index,
                set_local_pos_to_get_local_pos: set_local_pos_to_get_local_pos.clone(),
                bottom_set_locals: bottom_set_locals.clone(),
                this_has_default_to_primitive: true,
                local_reg_assignment_ips: &mut local_reg_assignment_ips,
                code: Some(code_rc.clone()),
            };
            if let Some(behavior) = behavior_for(def_code) {
                behavior.translate(&mut ctx);
            }
        }
        if let Some(restored) = stack.take_connected_output() {
            let mut restored = restored;
            restored.append(&mut output);
            output = restored;
        }

        if contains_inline(inline_ins, &ins) && is_set_local(def_code) {
            let prev_code = idx_usize
                .checked_sub(1)
                .and_then(|pos| replacements.code_ref().code.get(pos))
                .map(|prev| prev.definition.code);
            let dup_ok = prev_code == Some(op::Dup) && !jump_targets.contains(&(idx - 2));
            let plain_ok = !jump_targets.contains(&(idx - 1));
            if dup_ok || plain_ok {
                let reg_id = register_id(&ins);
                if let Some(value) = registers.get_cloned(reg_id) {
                    let not_coerced = value.get_not_coerced();
                    static_regs.insert(reg_id, not_coerced);
                }
                if let Some(pop) = pop_instruction(ins.get_address()) {
                    replacements.put(idx_usize, pop);
                }
                min_changed_ip = min_changed_ip.min(idx);
                if !replacements.batch_branches() {
                    important_offsets.take();
                }
            }
        }

        if is_get_local(def_code) {
            let reg_id = register_id(&ins);
            let allowed = substitution_allowed(reg_id, idx_usize, replacements);
            if let Some(static_value) = static_regs.get(&reg_id).filter(|_| allowed) {
                if stack.is_empty() {
                    return (false, -1);
                }
                stack.pop();
                let Some(pushins) = make_push(abc, &**static_value) else {
                    return (false, -1);
                };
                replacements.put(idx_usize, pushins.clone());
                min_changed_ip = min_changed_ip.min(idx);
                stack.push(static_value.clone_box());
                ins = pushins;
                if !replacements.batch_branches() {
                    important_offsets.take();
                }
            }
        }
        let def_code = ins.definition.code;

        let mut ok = super::branch::is_ok_code(def_code);
        if def_code == op::GetProperty {
            ok = false;
            if let Some(avi) = stack
                .peek()
                .and_then(|item| item.as_any().downcast_ref::<GetPropertyAvm2Item>())
                && let Some(array) = avi.object.as_any().downcast_ref::<NewArrayAvm2Item>()
                && array.values.is_empty()
            {
                stack.pop();
                stack.push(Box::new(UndefinedAvm2Item::new(None, None)));
                ok = true;
            }
        }
        if !ok {
            break;
        }

        if is_get_local(def_code) {
            let reg_id = register_id(&ins);
            let allowed = substitution_allowed(reg_id, idx_usize, replacements);
            if let Some(static_value) = static_regs.get(&reg_id).filter(|_| allowed) {
                if stack.is_empty() {
                    return (false, -1);
                }
                stack.pop();
                stack.push(static_value.clone_box());
            } else if reg_id > 0 {
                break;
            }
        }

        if def_code == op::Pop {
            if let Some(pop) = pop_instruction(ins.get_address()) {
                replacements.put(idx_usize, pop);
            }
            min_changed_ip = min_changed_ip.min(idx);
            idx += 1;
        } else if def_code == op::Jump {
            linear_execution = false;
            match replacements
                .code_ref()
                .adr2pos_nearest(ins.get_target_address(), true)
            {
                Ok(pos) => idx = pos,
                Err(_) => return (false, -1),
            }
        } else if is_if_or_switch {
            let outcome = super::branch::handle_branch(
                replacements,
                important_offsets,
                body,
                abc,
                &mut stack,
                &ins,
                idx,
                execution_start,
                linear_execution,
                path_invalidated,
                &execution_path,
            );
            match outcome {
                super::branch::BranchOutcome::FoldedReturn => return (false, -1),
                super::branch::BranchOutcome::EagerChanged(new_min) => {
                    min_changed_ip = min_changed_ip.min(new_min);
                    return (true, min_changed_ip);
                }
                super::branch::BranchOutcome::Continue(next_idx) => idx = next_idx,
            }
        } else {
            idx += 1;
        }
        instructions_processed += 1;
        let _ = class_index;
    }
    (false, -1)
}
