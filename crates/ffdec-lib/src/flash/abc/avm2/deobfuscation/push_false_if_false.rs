// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorPushFalseIfFalse.java`.

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::instruction_set_at;

/// Replaces `pushfalse; iffalse` traps with
/// `nop; jump` (Java `avm2CodeRemoveTraps`).
pub fn avm2_code_remove_traps(code: &mut Avm2Code, body: &MethodBody) {
    let refs = code.compute_code_predecessors(body);
    let nop_definition = instruction_set_at(op::Nop).cloned();
    let jump_definition = instruction_set_at(op::Jump).cloned();
    let (Some(nop_definition), Some(jump_definition)) = (nop_definition, jump_definition) else {
        return;
    };
    for ip in 1..code.code.len() {
        if code.code[ip].definition.code != op::IfFalse {
            continue;
        }
        if code.code[ip - 1].definition.code != op::PushFalse {
            continue;
        }
        if refs
            .get(&i32::try_from(ip).unwrap_or(i32::MAX))
            .is_some_and(|targets| targets.len() > 1)
        {
            continue;
        }
        code.code[ip - 1].definition = nop_definition.clone();
        code.code[ip].definition = jump_definition.clone();
    }
}
