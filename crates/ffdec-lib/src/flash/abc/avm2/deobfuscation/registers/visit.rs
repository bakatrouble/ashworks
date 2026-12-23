// SPDX-License-Identifier: LGPL-3.0-or-later
//! First-setter search of `AVM2DeobfuscatorRegisters`
//! (Java `getFirstRegisterSetter`/`visitCode`,
//! AVM2DeobfuscatorRegisters.java:238-428) over
//! `LocalDataArea` execution.
//!
//! Documented deviations: see `super` module doc
//! (jump-resolution failures abandon the search).
//! Java's anonymous `GraphSource` for `getBranches`
//! delegates only `adr2pos`/`pos2adr`; the port
//! collects branch targets directly.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_LOCAL_REG_INDEX;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::register_search::branch_targets;
use super::super::simple::init_local_regs;
use super::super::simple_walk::{is_get_local, is_set_local, local_reserved_count, register_id};

/// First register setter (Java
/// `getFirstRegisterSetter`): `(register, instruction)`.
pub(crate) fn get_first_register_setter(
    code: &Avm2Code,
    body: &MethodBody,
    abc: &Rc<Abc>,
    ignored: &HashSet<i32>,
    ignored_gets: &HashSet<i32>,
) -> Option<(i32, Avm2Instruction)> {
    if code.code.is_empty() {
        return None;
    }
    visit_code(code, body, abc, ignored, ignored_gets)
}

/// Whether an instruction branches (Java
/// `ins.isBranch()` over IfTypeIns/LookupSwitch).
fn is_branch(code: i32) -> bool {
    is_if_type(code) || code == op::LookupSwitch
}

fn visit_code(
    code: &Avm2Code,
    body: &MethodBody,
    abc: &Rc<Abc>,
    ignored: &HashSet<i32>,
    ignored_gets: &HashSet<i32>,
) -> Option<(i32, Avm2Instruction)> {
    let constants = Avm2ConstantPool::new(abc.clone());
    let mut local_data = LocalDataArea::new();
    init_local_regs(
        &mut local_data,
        local_reserved_count(abc, body),
        i32::try_from(body.max_locals).unwrap_or(i32::MAX),
        false,
    );
    local_data.local_registers.insert(0, EcmaValue::Null);
    let end_idx = i32::try_from(code.code.len()).unwrap_or(i32::MAX) - 1;

    let mut visited: HashSet<i32> = HashSet::new();
    let mut to_visit: VecDeque<(i32, Vec<EcmaValue>)> = VecDeque::new();
    to_visit.push_back((0, Vec::new()));

    while let Some((mut idx, stack_snapshot)) = to_visit.pop_front() {
        local_data.operand_stack = stack_snapshot;
        loop {
            if idx > end_idx || idx < 0 {
                break;
            }
            if visited.contains(&idx) {
                break;
            }
            visited.insert(idx);
            let index = usize::try_from(idx).unwrap_or(usize::MAX);
            let ins = code.code.get(index)?;
            let def_code = ins.definition.code;

            let required = behavior_for(def_code)
                .map_or(0, |behavior| behavior.stack_pop_count(ins, Some(abc)));
            if i32::try_from(local_data.operand_stack.len()).unwrap_or(i32::MAX) < required {
                // Java continues with the next queued path.
                break;
            }
            if let Some(behavior) = behavior_for(def_code) {
                // Java logs AVM2ExecutionException at SEVERE
                // and continues; the port drops the log.
                let _ = behavior.execute(&mut local_data, &constants, ins);
            }

            if let Some(hit) = visit_reg_hit(ins, ignored, ignored_gets) {
                return Some(hit);
            }

            idx += 1;
            if def_code == op::Jump {
                match code.adr2pos(ins.get_target_address()) {
                    Ok(target_idx) => idx = target_idx,
                    // Java throws TranslateException; the port
                    // abandons the search (RegistersOld precedent).
                    Err(_) => return None,
                }
            }
            if is_branch(def_code) {
                let branches = branch_targets(code, ins);
                let Some((&first, rest)) = branches.split_first() else {
                    break;
                };
                idx = first;
                for &branch_idx in rest {
                    if visited.contains(&branch_idx) {
                        continue;
                    }
                    to_visit.push_back((branch_idx, local_data.operand_stack.clone()));
                }
            }
            if matches!(def_code, op::ReturnValue | op::Throw | op::ReturnVoid) {
                break;
            }
        }
    }
    None
}

/// Register-hit probe of [`visit_code`].
fn visit_reg_hit(
    ins: &Avm2Instruction,
    ignored: &HashSet<i32>,
    ignored_gets: &HashSet<i32>,
) -> Option<(i32, Avm2Instruction)> {
    let def_code = ins.definition.code;
    if is_set_local(def_code) {
        let reg_id = register_id(ins);
        if !ignored.contains(&reg_id) {
            return Some((reg_id, ins.dup()));
        }
    } else if is_get_local(def_code) {
        let reg_id = register_id(ins);
        if !ignored.contains(&reg_id) && !ignored_gets.contains(&reg_id) {
            return Some((reg_id, ins.dup()));
        }
    } else if !matches!(
        def_code,
        op::Kill | op::Debug | op::DebugLine | op::DebugFile
    ) {
        for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
            if *operand_kind == DAT_LOCAL_REG_INDEX {
                let reg_id = ins.operands.get(operand_pos).copied().unwrap_or(0);
                if !ignored.contains(&reg_id) {
                    return Some((reg_id, ins.dup()));
                }
            }
        }
    }
    None
}
