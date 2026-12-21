// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2DeobfuscatorGetSet.java`:
//! symbolic re-execution detecting
//! `getlocal r; setlocal r` traps (replaced
//! by a pop), plus adjacent
//! `newfunction; pop` removal.
//!
//! Documented deviations:
//! - `DeobfuscatePopIns` replacement uses the
//!   plain Pop definition (port definitions
//!   are opcode-keyed; the subclass only
//!   differs in `toString`).
//! - The connected output list is detached
//!   per instruction (Java shares one list;
//!   port ownership forces take/re-set pairs).
//! - `staticRegs` inline-ins seeding is
//!   always empty (Java's only caller passes
//!   an empty list; preserved as written).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::not_compile_time_item::NotCompileTimeItem;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;

const EXECUTION_LIMIT: i32 = 30000;

fn register_id(ins: &Avm2Instruction) -> i32 {
    match ins.definition.code {
        op::GetLocal0 | op::SetLocal0 => 0,
        op::GetLocal1 | op::SetLocal1 => 1,
        op::GetLocal2 | op::SetLocal2 => 2,
        op::GetLocal3 | op::SetLocal3 => 3,
        _ => ins.operands.first().copied().unwrap_or(0),
    }
}

fn is_set_local(code: i32) -> bool {
    matches!(
        code,
        op::SetLocal | op::SetLocal0 | op::SetLocal1 | op::SetLocal2 | op::SetLocal3
    )
}

fn is_get_local(code: i32) -> bool {
    matches!(
        code,
        op::GetLocal | op::GetLocal0 | op::GetLocal1 | op::GetLocal2 | op::GetLocal3
    )
}

fn is_if_type_code(code: i32) -> bool {
    crate::flash::abc::avm2::instructions::if_type_ins::is_if_type(code) && code != op::Jump
}

/// Local reserved count (Java
/// `MethodBody.getLocalReservedCount`).
fn local_reserved_count(abc: &Abc, body: &MethodBody) -> i32 {
    let Some(method) = abc
        .methods
        .get(usize::try_from(body.method).unwrap_or(usize::MAX))
    else {
        return 1;
    };
    let mut pos = i32::try_from(method.params.len()).unwrap_or(0) + 1;
    if method.flags & 0x01 != 0 {
        pos += 1;
    }
    if method.flags & 0x04 != 0 {
        pos += 1;
    }
    pos
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java executeInstructions arity mirrors the upstream signature; the Java method ports branch-by-branch"
)]
fn execute_instructions(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    start: usize,
    code_rc: &Rc<Avm2Code>,
) {
    let end_idx = code.code.len().saturating_sub(1);
    let mut local_data = LocalData::create(
        vec![Rc::new(body.clone())],
        abc,
        HashMap::new(),
        Vec::new(),
        HashSet::new(),
        -1,
        HashSet::new(),
        class_index,
        script_index,
    );
    let reserved = local_reserved_count(abc, body);
    let max_regs = i32::try_from(body.max_locals).unwrap_or(0);
    let mut local_regs: crate::graph::fast_hasher::FastHashMap<
        i32,
        std::rc::Rc<dyn GraphTargetItem>,
    > = crate::graph::fast_hasher::fast_hash_map();
    for reg in 0..reserved {
        local_regs.insert(
            reg,
            std::rc::Rc::from(Box::new(NotCompileTimeItem::new(
                None,
                None,
                Some(Box::new(UndefinedAvm2Item::new(None, None))),
            )) as Box<dyn GraphTargetItem>),
        );
    }
    for reg in reserved..max_regs {
        local_regs.insert(
            reg,
            std::rc::Rc::from(
                Box::new(UndefinedAvm2Item::new(None, None)) as Box<dyn GraphTargetItem>
            ),
        );
    }
    let mut local_reg_types: crate::graph::fast_hasher::FastHashMap<i32, Box<dyn GraphTargetItem>> =
        crate::graph::fast_hasher::fast_hash_map();
    let mut local_reg_assignment_ips: crate::graph::fast_hasher::FastHashMap<i32, i32> =
        crate::graph::fast_hasher::fast_hash_map();
    let mut scope_stack = ScopeStack::new(true);
    let mut local_scope_stack = ScopeStack::new(true);
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<crate::graph::item_arena::ItemId> = Vec::new();
    let mut max_temp_index: i32 = 0;
    let set_local_pos_to_get_local_pos: Rc<
        std::cell::RefCell<
            crate::graph::fast_hasher::FastHashMap<
                i32,
                crate::graph::fast_hasher::FastHashSet<i32>,
            >,
        >,
    > = Rc::new(std::cell::RefCell::new(
        crate::graph::fast_hasher::fast_hash_map(),
    ));
    let bottom_set_locals: Rc<std::cell::RefCell<Vec<usize>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));

    // hoist the per-instruction
    // `Rc::new(body.clone())`; refreshed after
    // the in-loop `remove_instruction` sites.
    let mut body_rc = Rc::new(body.clone());
    let mut idx = i32::try_from(start).unwrap_or(i32::MAX);
    let mut processed = 0_i32;
    while idx >= 0 && idx <= i32::try_from(end_idx).unwrap_or(i32::MAX) {
        crate::ir::counters::add_path_step();
        if processed > EXECUTION_LIMIT {
            break;
        }
        let index = usize::try_from(idx).unwrap_or(usize::MAX);
        let Some(ins) = code.code.get(index).cloned() else {
            break;
        };
        let ins_code = ins.definition.code;

        if is_set_local(ins_code) {
            let reg_id = register_id(&ins);
            let top_is_same_reg = stack
                .peek_rc()
                .as_ref()
                .and_then(|item| item.as_any().downcast_ref::<LocalRegAvm2Item>())
                .is_some_and(|local| local.reg_index == reg_id);
            if !stack.is_empty() && top_is_same_reg {
                stack.pop();
                if let Some(pop_def) =
                    crate::flash::abc::avm2::instructions::instruction_set_at(op::Pop)
                {
                    let replacement = pop_def.clone();
                    if let Some(slot) = code.code.get_mut(index) {
                        slot.definition = replacement;
                        slot.operands.clear();
                    }
                }
                idx += 1;
                processed += 1;
                continue;
            }
        }

        if ins_code == op::NewFunction {
            if code
                .code
                .get(index + 1)
                .is_some_and(|next| next.definition.code == op::Pop)
            {
                code.remove_instruction(i32::try_from(index + 1).unwrap_or(-1), Some(body));
                code.remove_instruction(idx, Some(body));
                body_rc = Rc::new(body.clone());
                continue;
            }
        } else {
            let required = behavior_for(ins_code)
                .map_or(0, |behavior| behavior.stack_pop_count(&ins, Some(abc)));
            // SetLocal always pops one in Java
            // `getStackPopCount`; the port's
            // dynamic-stack placeholder reports 0.
            let required = if is_set_local(ins_code) {
                required.max(1)
            } else {
                required
            };
            if i32::try_from(stack.size()).unwrap_or(i32::MAX) < required {
                return;
            }
            let taken = stack.take_connected_output().unwrap_or_default();
            let mut combined: Vec<crate::graph::item_arena::ItemId> =
                crate::graph::item_arena::ids_from_boxes(
                    taken
                        .into_iter()
                        .map(crate::ir::node::Node::into_legacy)
                        .collect(),
                );
            combined.append(&mut output);
            let combined = crate::graph::item_arena::ids_to_boxes(&combined)
                .into_iter()
                .map(crate::ir::node::Node::from_legacy)
                .collect();
            stack.set_connected_output(0, combined, None);
            let mut ctx = InsTranslateCtx {
                local_data: &mut local_data,
                stack: &mut stack,
                ins: Rc::new(ins.clone()),
                output: &mut output,
                path: "",
                line_start_instruction: None,
                local_regs: &mut local_regs,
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
            if let Some(behavior) = behavior_for(ins_code) {
                behavior.translate(&mut ctx);
            }
            let _ = ctx;
            if let Some(restored) = stack.take_connected_output() {
                let mut restored: Vec<crate::graph::item_arena::ItemId> =
                    crate::graph::item_arena::ids_from_boxes(
                        restored
                            .into_iter()
                            .map(crate::ir::node::Node::into_legacy)
                            .collect(),
                    );
                restored.append(&mut output);
                output = restored;
            }
        }

        let ok = is_set_local(ins_code) || ins_code == op::Kill || is_get_local(ins_code);
        if !ok {
            break;
        }

        let mut ifed = false;
        if ins_code == op::Jump {
            let target = ins.get_target_address();
            match code.adr2pos_nearest(target, true) {
                Ok(pos) => idx = pos,
                Err(_) => return,
            }
        } else if is_if_type_code(ins_code) {
            if stack.is_empty() {
                return;
            }
            stack.pop();
            ifed = true;
        } else {
            idx += 1;
        }
        processed += 1;
        if ifed {
            break;
        }
    }
}

/// Trap removal entry (Java
/// `avm2CodeRemoveTraps`).
pub fn avm2_code_remove_traps(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
) {
    code.remove_dead_code(body);
    remove_obfuscation_get_sets(code, body, abc, script_index, class_index, is_static);
}

fn remove_obfuscation_get_sets(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
) {
    if code.code.is_empty() {
        return;
    }
    let code_rc = Rc::new(code.clone());
    let mut i = 0_usize;
    while i < code.code.len() {
        execute_instructions(
            code,
            body,
            abc,
            script_index,
            class_index,
            is_static,
            i,
            &code_rc,
        );
        i += 1;
    }
}
