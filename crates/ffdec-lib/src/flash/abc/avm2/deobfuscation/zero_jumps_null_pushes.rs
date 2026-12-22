// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorZeroJumpsNullPushes.java`.
//!
//! Documented deviation: Java's identity-set
//! removal becomes the port's structural
//! (address/code/operands) match in
//! `remove_instructions` (see its module doc).

use std::collections::HashSet;

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::graph::graph_source_item::GraphSourceItem;

fn is_simple_push(code: i32) -> bool {
    matches!(
        code,
        op::PushByte
            | op::PushDouble
            | op::PushFalse
            | op::PushInt
            | op::PushNan
            | op::PushNull
            | op::PushShort
            | op::PushString
            | op::PushTrue
            | op::PushUInt
            | op::PushUndefined
    )
}

pub(super) fn remove_zero_jumps_with_ref(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    min_changed_ip_ref: &crate::helpers::reference::Reference<i32>,
) -> bool {
    let mut min_changed_ip = -1_i32;
    let removed: Vec<_> = code
        .code
        .iter()
        .enumerate()
        .filter(|(_, ins)| {
            ins.definition.code == op::Jump && ins.operands.first().copied() == Some(0)
        })
        .map(|(index, ins)| {
            if min_changed_ip == -1 {
                min_changed_ip = i32::try_from(index).unwrap_or(i32::MAX);
            }
            ins.dup()
        })
        .collect();
    min_changed_ip_ref.set_val(min_changed_ip);
    if !removed.is_empty() {
        code.remove_instructions(&removed, Some(body));
    }
    !removed.is_empty()
}

pub(super) fn remove_zero_jumps(code: &mut Avm2Code, body: &mut MethodBody) -> bool {
    let removed: Vec<_> = code
        .code
        .iter()
        .filter(|ins| ins.definition.code == op::Jump && ins.operands.first().copied() == Some(0))
        .map(super::super::instructions::avm2_instruction::Avm2Instruction::dup)
        .collect();
    if !removed.is_empty() {
        code.remove_instructions(&removed, Some(body));
    }
    !removed.is_empty()
}

pub(super) fn remove_null_pushes(code: &mut Avm2Code, body: &mut MethodBody) -> bool {
    let candidate = (1..code.code.len()).any(|i| {
        code.code[i].definition.code == op::Pop
            && (is_simple_push(code.code[i - 1].definition.code)
                || (i > 1
                    && code.code[i - 1].definition.code == op::Not
                    && is_simple_push(code.code[i - 2].definition.code)))
    });
    if !candidate {
        return false;
    }
    let offsets = code.get_important_offsets(Some(body), true);
    let mut boundaries: HashSet<i64> = HashSet::new();
    let mut address = code.code.first().map_or(0, GraphSourceItem::get_address);
    if address < 0 {
        return remove_null_pushes_individually(code, body);
    }
    for ins in &code.code {
        if ins.get_address() != address || ins.get_bytes_length() <= 0 {
            return remove_null_pushes_individually(code, body);
        }
        boundaries.insert(address);
        address += i64::from(ins.get_bytes_length());
    }
    boundaries.insert(address);
    if !offsets.is_subset(&boundaries) {
        return remove_null_pushes_individually(code, body);
    }

    let mut kept: Vec<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction> =
        Vec::new();
    let mut important: Vec<bool> = Vec::new();
    let mut removed: Vec<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction> =
        Vec::new();
    let mut pending_boundary = false;
    for ins in code
        .code
        .iter()
        .map(super::super::instructions::avm2_instruction::Avm2Instruction::dup)
    {
        let boundary = pending_boundary || offsets.contains(&ins.get_address());
        pending_boundary = false;
        let count = kept.len();
        let mut first: i64 = -1;
        if ins.definition.code == op::Pop && !boundary {
            if count > 0 && is_simple_push(kept[count - 1].definition.code) {
                first = i64::try_from(count - 1).unwrap_or(-1);
            } else if count > 1
                && kept[count - 1].definition.code == op::Not
                && !important[count - 1]
                && is_simple_push(kept[count - 2].definition.code)
            {
                first = i64::try_from(count - 2).unwrap_or(-1);
            }
        }
        if first >= 0 {
            let first_usize = usize::try_from(first).unwrap_or(0);
            // A target at the removed push moves
            // to the next surviving instruction.
            pending_boundary = important[first_usize];
            removed.push(ins);
            while kept.len() > first_usize {
                if let Some(tail) = kept.pop() {
                    removed.push(tail);
                }
                important.pop();
            }
        } else {
            kept.push(ins);
            important.push(boundary);
        }
    }
    if !removed.is_empty() {
        code.remove_instructions(&removed, Some(body));
    }
    !removed.is_empty()
}

fn remove_null_pushes_individually(code: &mut Avm2Code, body: &mut MethodBody) -> bool {
    let mut result = false;
    let mut offsets = code.get_important_offsets(Some(body), true);
    let mut i: i32 = 0;
    while i < i32::try_from(code.code.len()).unwrap_or(i32::MAX) {
        if i == 0 {
            i += 1;
            continue;
        }
        let index = usize::try_from(i).unwrap_or(0);
        let ins2_code = code.code[index].definition.code;
        let ins2_addr = code.code[index].get_address();
        let ins1_code = code.code[index - 1].definition.code;
        let ins1_addr = code.code[index - 1].get_address();
        if ins2_code == op::Pop && !offsets.contains(&ins2_addr) && is_simple_push(ins1_code) {
            code.remove_instruction(i - 1, Some(body));
            i -= 1;
            code.remove_instruction(i, Some(body));
            i -= 1;
            offsets = code.get_important_offsets(Some(body), true);
            result = true;
        } else if i >= 2
            && ins2_code == op::Pop
            && ins1_code == op::Not
            && !offsets.contains(&ins2_addr)
            && !offsets.contains(&ins1_addr)
            && is_simple_push(code.code[index - 2].definition.code)
        {
            code.remove_instruction(i - 2, Some(body));
            i -= 1;
            code.remove_instruction(i - 1, Some(body));
            i -= 1;
            code.remove_instruction(i, Some(body));
            i -= 1;
            offsets = code.get_important_offsets(Some(body), true);
            result = true;
        }
        i += 1;
    }
    result
}

/// Trap removal entry (Java
/// `avm2CodeRemoveTraps`).
pub fn avm2_code_remove_traps(code: &mut Avm2Code, body: &mut MethodBody) {
    remove_zero_jumps(code, body);
    remove_null_pushes(code, body);
}
