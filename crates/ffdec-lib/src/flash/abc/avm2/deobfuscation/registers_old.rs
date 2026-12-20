// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2DeobfuscatorRegistersOld.java`
//! (extends SimpleOld): speculative register
//! substitution with rollback.
//!
//! Documented deviations:
//! - Working bodies/codes are cloned pairs
//!   (Java clones `MethodBody` whose code is
//!   shared); results copy back into the
//!   caller's body/code at the end.
//! - Jump-target resolution failures abandon
//!   the current register search instead of
//!   throwing (Java propagates
//!   `TranslateException` out of the remover).

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Exception, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::not_compile_time_item::NotCompileTimeItem;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;

use super::simple_old::{
    is_get_local, is_set_local, local_reserved_count, register_id, required_pops,
};

fn is_branch(ins: &Avm2Instruction) -> bool {
    ins.definition.if_type || ins.definition.code == op::LookupSwitch
}

fn get_repeatedly_assigned_registers(code: &Avm2Code, body: &MethodBody) -> HashSet<i32> {
    let mut repeated: HashSet<i32> = HashSet::new();
    if !body.exceptions.is_empty() {
        return repeated;
    }
    let mut assigned: HashSet<i32> = HashSet::new();
    for ins in &code.code {
        if (is_branch(ins) && ins.definition.code != op::Jump)
            || ins.definition.code == op::NewFunction
        {
            return HashSet::new();
        }
        if is_set_local(ins.definition.code) {
            let reg = register_id(ins);
            if !assigned.insert(reg) {
                repeated.insert(reg);
            }
        }
    }
    repeated
}

pub(crate) fn branch_targets(code: &Avm2Code, ins: &Avm2Instruction) -> Vec<i32> {
    let mut ret = Vec::new();
    let push_target = |address: i64, ret: &mut Vec<i32>| {
        if let Ok(pos) = code.adr2pos_nearest(address, true) {
            ret.push(pos);
        }
    };
    if crate::flash::abc::avm2::instructions::if_type_ins::is_if_type(ins.definition.code) {
        push_target(ins.get_target_address(), &mut ret);
        if ins.definition.code != op::Jump {
            push_target(
                ins.get_address() + i64::from(ins.get_bytes_length()),
                &mut ret,
            );
        }
    }
    if ins.definition.code == op::LookupSwitch {
        if let Some(default_offset) = ins.operands.first().copied() {
            push_target(ins.get_address() + i64::from(default_offset), &mut ret);
        }
        for case_offset in ins.operands.iter().skip(2) {
            push_target(ins.get_address() + i64::from(*case_offset), &mut ret);
        }
    }
    ret
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java visitCode arity mirrors the upstream signature; the Java method ports section-by-section"
)]
fn visit_code(
    code: &Avm2Code,
    code_rc: &Rc<Avm2Code>,
    body: &MethodBody,
    abc: &Rc<Abc>,
    local_data: &mut LocalData,
    ignored: &HashSet<i32>,
    ignored_gets: &HashSet<i32>,
    is_static: bool,
) -> Option<(i32, Avm2Instruction)> {
    let mut exception_targets: HashMap<i32, Vec<(Exception, i32)>> = HashMap::new();
    for exception in &body.exceptions {
        let Ok(start_ip) = code.adr2pos_nearest(i64::from(exception.from_offset), true) else {
            continue;
        };
        let Ok(target_ip) = code.adr2pos_nearest(i64::from(exception.target_offset), true) else {
            continue;
        };
        exception_targets
            .entry(start_ip)
            .or_default()
            .push((exception.clone(), target_ip));
    }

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
    local_regs.insert(
        0,
        std::rc::Rc::from(Box::new(NullAvm2Item::new(None, None)) as Box<dyn GraphTargetItem>),
    );
    let mut local_reg_types: crate::graph::fast_hasher::FastHashMap<i32, Box<dyn GraphTargetItem>> =
        crate::graph::fast_hasher::fast_hash_map();
    let mut local_reg_assignment_ips: crate::graph::fast_hasher::FastHashMap<i32, i32> =
        crate::graph::fast_hasher::fast_hash_map();
    let mut scope_stack = ScopeStack::new(true);
    let mut local_scope_stack = ScopeStack::new(true);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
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
    // `Rc::new(body.clone())` (body is immutable
    // during this walk; Java shares the object).
    let body_rc = Rc::new(body.clone());
    let end_idx = i32::try_from(code.code.len()).unwrap_or(i32::MAX) - 1;
    let mut visited: Vec<bool> = vec![false; code.code.len()];
    let mut queue: VecDeque<(i32, TranslateStack)> = VecDeque::new();
    queue.push_back((0, TranslateStack::new(Some("deo".to_string()))));

    while let Some((mut idx, mut stack)) = queue.pop_front() {
        loop {
            crate::ir::counters::add_path_step();
            if idx > end_idx || idx < 0 {
                break;
            }
            let index = usize::try_from(idx).unwrap_or(usize::MAX);
            if visited[index] {
                break;
            }
            visited[index] = true;

            if let Some(pairs) = exception_targets.get(&idx).cloned() {
                for (exception, target_ip) in pairs {
                    let mut target_stack = stack.clone();
                    target_stack.push(Box::new(ExceptionAvm2Item::new(exception)));
                    queue.push_back((target_ip, target_stack));
                }
            }

            let ins = code.code[index].clone();
            let def_code = ins.definition.code;
            let required = required_pops(&ins, Some(abc));
            if i32::try_from(stack.size()).unwrap_or(i32::MAX) < required {
                break;
            }
            if matches!(def_code, op::ReturnValue | op::Throw | op::ReturnVoid) {
                break;
            }
            {
                let taken = stack.take_connected_output().unwrap_or_default();
                let mut combined: Vec<Box<dyn GraphTargetItem>> = taken
                    .into_iter()
                    .map(crate::ir::node::Node::into_legacy)
                    .collect();
                combined.append(&mut output);
                let combined = combined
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
                if let Some(behavior) = behavior_for(def_code) {
                    behavior.translate(&mut ctx);
                }
            }
            if let Some(restored) = stack.take_connected_output() {
                let mut restored: Vec<Box<dyn GraphTargetItem>> = restored
                    .into_iter()
                    .map(crate::ir::node::Node::into_legacy)
                    .collect();
                restored.append(&mut output);
                output = restored;
            }

            if is_set_local(def_code) {
                let reg_id = register_id(&ins);
                if !ignored.contains(&reg_id) {
                    return Some((reg_id, ins));
                }
            } else if is_get_local(def_code) {
                let reg_id = register_id(&ins);
                if !ignored.contains(&reg_id) && !ignored_gets.contains(&reg_id) {
                    return Some((reg_id, ins));
                }
            } else if def_code != op::Kill && def_code != op::Debug {
                for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
                    // DAT_LOCAL_REG_INDEX value
                    // (definition_table constant).
                    if *operand_kind
                        == crate::flash::abc::avm2::instructions::generated::definition_table::DAT_LOCAL_REG_INDEX
                    {
                        let reg_id = ins.operands.get(operand_pos).copied().unwrap_or(0);
                        if !ignored.contains(&reg_id) {
                            return Some((reg_id, ins));
                        }
                    }
                }
            }

            idx += 1;
            if def_code == op::Jump {
                match code.adr2pos_nearest(ins.get_target_address(), true) {
                    Ok(pos) => idx = pos,
                    Err(_) => return None,
                }
            }
            if is_branch(&ins) {
                let branches = branch_targets(code, &ins);
                if !branches.is_empty() {
                    idx = branches[0];
                    for next in branches.iter().skip(1) {
                        let next_usize = usize::try_from(*next).unwrap_or(usize::MAX);
                        if next_usize < visited.len() && visited[next_usize] {
                            continue;
                        }
                        queue.push_back((*next, stack.clone()));
                    }
                }
            }
        }
    }
    None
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
    let mut work_body = body.clone();
    let mut work_code = code.clone();

    let mut ignored_regs: HashSet<i32> = (0..local_reserved_count(abc, &work_body)).collect();
    ignored_regs.extend(get_repeatedly_assigned_registers(&work_code, &work_body));

    let mut listed_regs: Vec<i32> = Vec::new();
    let mut listed_bodies: Vec<(MethodBody, Avm2Code)> = Vec::new();
    let mut ignored_gets: HashSet<i32> = HashSet::new();

    loop {
        let before = (work_body.clone(), work_code.clone());
        let mut local_data =
            super::simple_old::new_local_data(&work_body, abc, script_index, class_index);
        let code_rc = Rc::new(work_code.clone());
        let Some((set_reg, assignment)) = visit_code(
            &work_code,
            &code_rc,
            &work_body,
            abc,
            &mut local_data,
            &ignored_regs,
            &ignored_gets,
            is_static,
        ) else {
            break;
        };

        if let Some(lindex) = listed_regs.iter().position(|reg| *reg == set_reg) {
            let (rolled_body, rolled_code) = listed_bodies[lindex].clone();
            work_body = rolled_body;
            work_code = rolled_code;
            ignored_regs.insert(set_reg);
            for i in (lindex..listed_regs.len()).rev() {
                let reg = listed_regs.remove(i);
                listed_bodies.remove(i);
                ignored_gets.remove(&reg);
            }
            continue;
        }

        if is_set_local(assignment.definition.code) || is_get_local(assignment.definition.code) {
            let snapshot = Rc::new(work_code.clone());
            super::simple_old::remove_obfuscation_ifs(
                &mut work_code,
                &snapshot,
                &mut work_body,
                abc,
                script_index,
                class_index,
                is_static,
                std::slice::from_ref(&assignment),
            );
        }
        if is_get_local(assignment.definition.code) {
            ignored_gets.insert(set_reg);
        }
        listed_regs.push(set_reg);
        listed_bodies.push(before);
    }

    if !listed_regs.is_empty() {
        // Inlining a later register can make
        // earlier branches constant; revisit
        // with the full SimpleOld pass.
        super::simple_old::avm2_code_remove_traps(
            &mut work_code,
            &mut work_body,
            abc,
            script_index,
            class_index,
            is_static,
        );
    }
    work_code.remove_dead_code(&mut work_body);
    *body = work_body;
    *code = work_code;
}
