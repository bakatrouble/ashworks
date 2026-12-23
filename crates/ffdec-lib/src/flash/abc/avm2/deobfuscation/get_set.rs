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

use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use super::get_set_walk::GetSetWalk;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::Avm2CodeDupExt;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;

pub(crate) const EXECUTION_LIMIT: i32 = 30000;

pub(crate) fn register_id(ins: &Avm2Instruction) -> i32 {
    match ins.definition.code {
        op::GetLocal0 | op::SetLocal0 => 0,
        op::GetLocal1 | op::SetLocal1 => 1,
        op::GetLocal2 | op::SetLocal2 => 2,
        op::GetLocal3 | op::SetLocal3 => 3,
        _ => ins.operands.first().copied().unwrap_or(0),
    }
}

pub(crate) fn is_set_local(code: i32) -> bool {
    matches!(
        code,
        op::SetLocal | op::SetLocal0 | op::SetLocal1 | op::SetLocal2 | op::SetLocal3
    )
}

pub(crate) fn is_get_local(code: i32) -> bool {
    matches!(
        code,
        op::GetLocal | op::GetLocal0 | op::GetLocal1 | op::GetLocal2 | op::GetLocal3
    )
}

pub(crate) fn is_if_type_code(code: i32) -> bool {
    is_if_type(code) && code != op::Jump
}

/// Local reserved count (Java
/// `MethodBody.getLocalReservedCount`).
pub(crate) fn local_reserved_count(abc: &Abc, body: &MethodBody) -> i32 {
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

/// Arguments for [`execute_instructions`].
pub(crate) struct ExecuteInstructionsInputs<'a> {
    pub code: &'a mut Avm2Code,
    pub body: &'a mut MethodBody,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub start: usize,
    pub code_rc: &'a Rc<Avm2Code>,
}

fn execute_instructions(args: ExecuteInstructionsInputs) {
    let mut walk = GetSetWalk::new(args);
    walk.run();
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
    let code_rc = Rc::new(code.dup());
    let mut i = 0_usize;
    while i < code.code.len() {
        execute_instructions(ExecuteInstructionsInputs {
            code,
            body,
            abc,
            script_index,
            class_index,
            is_static,
            start: i,
            code_rc: &code_rc,
        });
        i += 1;
    }
}
