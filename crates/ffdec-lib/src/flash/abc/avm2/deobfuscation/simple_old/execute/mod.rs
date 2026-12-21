// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimpleOld.executeInstructions`
//! (symbolic execution folding constant branches; see
//! `super` module doc). Documented deviation: the
//! static-register substitution carries a conservative
//! reassignment guard (see `super::substitution_guard`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::fast_hasher::{FastHashMap, FastHashSet, fast_hash_map};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::ExprRef;

use super::ir_walk::{convert_stack_item, static_ir_cached};
use super::replacements::InstructionReplacements;
use super::{
    ResettableLocalRegs, is_get_local, is_set_local, make_push, register_id, required_pops,
};

const EXECUTION_LIMIT: i32 = 30000;

mod helpers;

use helpers::contains_inline;
pub(super) use helpers::pop_instruction;

#[expect(
    clippy::too_many_arguments,
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::implicit_hasher,
    reason = "Java executeInstructions arity mirrors the upstream signature; the Java method ports branch-by-branch; Java maps are the port HashMap"
)]
pub fn execute_instructions(
    replacements: &mut InstructionReplacements<'_>,
    important_offsets: &mut Option<HashSet<i64>>,
    static_regs: &mut FastHashMap<i32, Box<dyn GraphTargetItem>>,
    static_reg_ir: &mut HashMap<i32, ExprRef>,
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
    let mut output: Vec<crate::graph::item_arena::ItemId> = Vec::new();
    let mut stack = TranslateStack::new(Some(String::new()));
    let mut local_reg_types: FastHashMap<i32, Box<dyn GraphTargetItem>> = fast_hash_map();
    let mut local_reg_assignment_ips: FastHashMap<i32, i32> = fast_hash_map();
    let mut scope_stack = ScopeStack::new(true);
    let mut local_scope_stack = ScopeStack::new(true);
    let mut max_temp_index: i32 = 0;
    let set_local_pos_to_get_local_pos: Rc<std::cell::RefCell<FastHashMap<i32, FastHashSet<i32>>>> =
        Rc::new(std::cell::RefCell::new(fast_hash_map()));
    let bottom_set_locals: Rc<std::cell::RefCell<Vec<usize>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));

    //  substitution guard (see
    // `super::substitution_guard` module doc).
    let guard =
        super::substitution_guard::SubstitutionGuard::new(replacements.code_ref(), inline_ins);

    // hoist the per-instruction
    // `Rc::new(body.clone())` (was cloned per
    // translated instruction; Java clients share
    // the live MethodBody object). Refreshed
    // after every in-loop `flush(body)` below so
    // ctx readers never see a staler snapshot
    // than the previous per-instruction clone.
    let mut body_rc = Rc::new(body.clone());
    let execution_start = i32::try_from(start).unwrap_or(i32::MAX);
    let mut idx = execution_start;
    let mut instructions_processed = 0_i32;
    let mut linear_execution = true;
    let mut execution_path: Vec<i32> = Vec::new();
    let mut path_invalidated = false;
    let mut min_changed_ip = i32::MAX;

    loop {
        crate::ir::counters::add_path_step();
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
            body_rc = Rc::new(body.clone());
            ins = replacements.get(idx_usize);
        }

        if def_code == op::Dup
            && let Some((top, top_ir)) = stack.pop_entry_impl()
        {
            let top_rc = crate::graph::unit_arena::must_rc(top);
            let simplified = top_rc.simplify("", top);
            // IR twin: simplify the recorded IR (shared,
            // no tree clone), converting on demand only
            // when the entry carried none.
            let simplified_ir = match top_ir {
                Some(ir) => crate::ir::simplify::simplify(&ir, "", &mut stack.ir_eval),
                None => convert_stack_item(&mut stack, local_data, simplified),
            };
            stack.push_ir(simplified, simplified_ir);
        }

        if def_code == op::Pop && !stack.is_empty() {
            let is_new_function = stack
                .peek_rc()
                .as_ref()
                .and_then(|item| item.as_any().downcast_ref::<NewFunctionAvm2Item>())
                .is_some();
            if is_new_function {
                replacements.flush(body);
                body_rc = Rc::new(body.clone());
                let fins_address = stack
                    .peek_rc()
                    .as_ref()
                    .and_then(|item| item.get_src())
                    .map(|src| crate::graph::unit_arena::must_source_rc(src).get_address());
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
            let mut combined = crate::graph::item_arena::ids_from_nodes(taken);
            combined.append(&mut output);
            let combined = crate::graph::item_arena::ids_to_boxes(&combined)
                .into_iter()
                .map(crate::ir::node::Node::from_legacy)
                .collect();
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
                method_body: Some(body_rc.clone()),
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
            let mut restored = crate::graph::item_arena::ids_from_nodes(restored);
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
                    let not_coerced = value.get_not_coerced(
                        crate::graph::item_arena::alloc_current(value.clone_box()),
                    );
                    // Record conversion once here; every
                    // later substitution shares this IR.
                    let ir = convert_stack_item(&mut stack, local_data, not_coerced);
                    static_reg_ir.insert(reg_id, ir);
                    static_regs.insert(reg_id, crate::graph::item_arena::clone_id(not_coerced));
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
            let allowed = guard.allowed(replacements.code_ref(), reg_id, idx_usize);
            if let Some(static_value) = static_regs.get(&reg_id).filter(|_| allowed) {
                if stack.is_empty() {
                    return (false, -1);
                }
                let _ = stack.pop_entry_impl();
                let Some(pushins) = make_push(abc, &**static_value) else {
                    return (false, -1);
                };
                replacements.put(idx_usize, pushins.clone());
                min_changed_ip = min_changed_ip.min(idx);
                let ir = static_ir_cached(
                    &mut stack,
                    local_data,
                    reg_id,
                    crate::graph::item_arena::alloc_current(static_value.clone_box()),
                    static_reg_ir,
                );
                crate::ir::counters::add_cloned(1);
                stack.push_ir(
                    crate::graph::item_arena::alloc_current(static_value.clone_box()),
                    ir,
                );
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
                .peek_rc()
                .as_ref()
                .and_then(|item| item.as_any().downcast_ref::<GetPropertyAvm2Item>())
                && let Some(array) = crate::graph::unit_arena::must_rc(avi.object)
                    .as_any()
                    .downcast_ref::<NewArrayAvm2Item>()
                && array.values.is_empty()
            {
                stack.pop();
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    UndefinedAvm2Item::new(None, None),
                )));
                ok = true;
            }
        }
        if !ok {
            break;
        }

        if is_get_local(def_code) {
            let reg_id = register_id(&ins);
            let allowed = guard.allowed(replacements.code_ref(), reg_id, idx_usize);
            if let Some(static_value) = static_regs.get(&reg_id).filter(|_| allowed) {
                if stack.is_empty() {
                    return (false, -1);
                }
                let _ = stack.pop_entry_impl();
                let ir = static_ir_cached(
                    &mut stack,
                    local_data,
                    reg_id,
                    crate::graph::item_arena::alloc_current(static_value.clone_box()),
                    static_reg_ir,
                );
                crate::ir::counters::add_cloned(1);
                stack.push_ir(
                    crate::graph::item_arena::alloc_current(static_value.clone_box()),
                    ir,
                );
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
                local_data,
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
