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

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::Avm2CodeDupExt;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::model::local_data::LocalDataParts;

use super::register_search_walk::VisitWalk;
use super::simple_walk::{is_get_local, is_set_local, local_reserved_count, register_id};
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;

pub(crate) fn is_branch(ins: &Avm2Instruction) -> bool {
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
    if is_if_type(ins.definition.code) {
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

/// Arguments for [`visit_code`].
pub(crate) struct VisitCodeInputs<'a> {
    pub code: &'a Avm2Code,
    pub code_rc: &'a Rc<Avm2Code>,
    pub body: &'a MethodBody,
    pub abc: &'a Rc<Abc>,
    pub local_data: &'a mut LocalDataParts,
    pub ignored: &'a HashSet<i32>,
    pub ignored_gets: &'a HashSet<i32>,
    pub is_static: bool,
}

#[must_use]
fn visit_code(args: VisitCodeInputs) -> Option<(i32, Avm2Instruction)> {
    let mut walk = VisitWalk::new(args);
    walk.run()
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
    let mut work_code = code.dup();

    let mut ignored_regs: HashSet<i32> = (0..local_reserved_count(abc, &work_body)).collect();
    ignored_regs.extend(get_repeatedly_assigned_registers(&work_code, &work_body));

    let mut listed_regs: Vec<i32> = Vec::new();
    let mut listed_bodies: Vec<(MethodBody, Avm2Code)> = Vec::new();
    let mut ignored_gets: HashSet<i32> = HashSet::new();

    loop {
        let before = (work_body.clone(), work_code.dup());
        let mut local_data =
            super::simple_walk::new_local_data(&work_body, abc, script_index, class_index);
        let code_rc = Rc::new(work_code.dup());
        let Some((set_reg, assignment)) = visit_code(VisitCodeInputs {
            code: &work_code,
            code_rc: &code_rc,
            body: &work_body,
            abc,
            local_data: &mut local_data,
            ignored: &ignored_regs,
            ignored_gets: &ignored_gets,
            is_static,
        }) else {
            break;
        };

        if let Some(lindex) = listed_regs.iter().position(|reg| *reg == set_reg) {
            let (rolled_body, rolled_code) = (
                listed_bodies[lindex].0.clone(),
                listed_bodies[lindex].1.dup(),
            );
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
            let snapshot = Rc::new(work_code.dup());
            super::simple_walk::remove_obfuscation_ifs(
                super::simple_walk::driver::RemoveObfuscationIfsInputs {
                    code: &mut work_code,
                    code_rc: &snapshot,
                    body: &mut work_body,
                    abc,
                    script_index,
                    class_index,
                    is_static,
                    inline_ins: std::slice::from_ref(&assignment),
                },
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
        super::simple_walk::avm2_code_remove_traps(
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
