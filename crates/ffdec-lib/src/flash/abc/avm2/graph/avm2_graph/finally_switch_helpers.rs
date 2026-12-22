// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-switch search helpers split of
//! `AVM2Graph`: `findLookupSwitchWithGetLocal`,
//! `findAllPops`, `getRealRefs`,
//! `findFinallySelectorSwitch`, plus register-id
//! extraction mirroring `SetLocalTypeIns` /
//! `GetLocalTypeIns.getRegisterId`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::make_graph::search_part;
use crate::graph::graph_part::{GraphPartRef, contains_part};

/// Register id of a setlocal instruction, if any
/// (Java `SetLocalTypeIns.getRegisterId`).
#[must_use]
pub fn set_local_register_id(ins: &Avm2Instruction) -> Option<i32> {
    local_register_id(
        ins,
        avm2_instructions::SetLocal,
        avm2_instructions::SetLocal0,
    )
}

/// Register id of a getlocal instruction, if any
/// (Java `GetLocalTypeIns.getRegisterId`).
#[must_use]
pub fn get_local_register_id(ins: &Avm2Instruction) -> Option<i32> {
    local_register_id(
        ins,
        avm2_instructions::GetLocal,
        avm2_instructions::GetLocal0,
    )
}

fn local_register_id(ins: &Avm2Instruction, generic: i32, zero_opcode: i32) -> Option<i32> {
    let code = ins.definition.code;
    if code == generic {
        ins.operands.first().copied()
    } else if (zero_opcode..zero_opcode + 4).contains(&code) {
        Some(code - zero_opcode)
    } else {
        None
    }
}

/// Whether the instruction is a setlocal (Java
/// `instanceof SetLocalTypeIns`).
#[must_use]
pub fn is_set_local_ins(ins: &Avm2Instruction) -> bool {
    set_local_register_id(ins).is_some()
}

/// Whether the instruction is a getlocal (Java
/// `instanceof GetLocalTypeIns`).
#[must_use]
pub fn is_get_local_ins(ins: &Avm2Instruction) -> bool {
    get_local_register_id(ins).is_some()
}

/// Whether the instruction has the given opcode
/// (Java `instanceof` checks on `*Ins` classes).
#[must_use]
pub fn is_opcode(ins: &Avm2Instruction, opcode: i32) -> bool {
    ins.definition.code == opcode
}

/// `stackpos_after` for an instruction (Java
/// `codeStats.instructionStats[ip].stackpos_after`;
/// 0 when stats are absent — Java would NPE here,
/// documented guard).
#[must_use]
pub fn stack_pos_after(local_data: &Avm2LocalData, ip: usize) -> i32 {
    local_data
        .code_stats
        .as_ref()
        .and_then(|stats| {
            stats
                .borrow()
                .instruction_stats
                .get(ip)
                .map(|entry| entry.stack_pos_after)
        })
        .unwrap_or(0)
}

/// `stackpos` for an instruction (Java
/// `codeStats.instructionStats[ip].stackpos`).
#[must_use]
pub fn stack_pos(local_data: &Avm2LocalData, ip: usize) -> i32 {
    local_data
        .code_stats
        .as_ref()
        .and_then(|stats| {
            stats
                .borrow()
                .instruction_stats
                .get(ip)
                .map(|entry| entry.stack_pos)
        })
        .unwrap_or(0)
}

/// Finds a lookupswitch part fed by `getlocal reg`
/// then `convert_i` (Java
/// `findLookupSwitchWithGetLocal`).
pub fn find_lookup_switch_with_get_local(
    code: &[Avm2Instruction],
    register_id: i32,
    part: &GraphPartRef,
) -> Option<GraphPartRef> {
    let mut visited: Vec<GraphPartRef> = Vec::new();
    find_lookup_switch_inner(code, register_id, part, &mut visited)
}

fn find_lookup_switch_inner(
    code: &[Avm2Instruction],
    register_id: i32,
    part: &GraphPartRef,
    visited: &mut Vec<GraphPartRef>,
) -> Option<GraphPartRef> {
    if contains_part(visited, part) {
        return None;
    }
    visited.push(part.clone());
    let (end, next_parts) = {
        let borrowed = part.borrow();
        (borrowed.end, borrowed.next_parts.clone())
    };
    // Java shape: height >= 3, end=LookupSwitch,
    // end-1=ConvertI, end-2=GetLocalTypeIns.
    if part.borrow().get_height() >= 3
        && end >= 2
        && code
            .get(usize::try_from(end).unwrap_or(0))
            .is_some_and(|ins| is_opcode(ins, avm2_instructions::LookupSwitch))
        && code
            .get(usize::try_from(end - 1).unwrap_or(0))
            .is_some_and(|ins| is_opcode(ins, avm2_instructions::ConvertI))
        && code
            .get(usize::try_from(end - 2).unwrap_or(0))
            .is_some_and(|ins| get_local_register_id(ins) == Some(register_id))
    {
        return Some(part.clone());
    }
    for next in &next_parts {
        if let Some(found) = find_lookup_switch_inner(code, register_id, next, visited) {
            return Some(found);
        }
    }
    None
}

/// Finds all pops at a stack level (Java
/// `findAllPops`): first ip in each walked part
/// whose `stackpos_after == stack_level - 1`.
pub fn find_all_pops(
    local_data: &Avm2LocalData,
    code: &[Avm2Instruction],
    stack_level: i32,
    part: &GraphPartRef,
    found_ips: &mut Vec<i32>,
    found_parts: &mut Vec<GraphPartRef>,
    visited: &mut Vec<GraphPartRef>,
) {
    if contains_part(visited, part) {
        return;
    }
    visited.push(part.clone());
    let (start, end, next_parts) = {
        let borrowed = part.borrow();
        (borrowed.start, borrowed.end, borrowed.next_parts.clone())
    };
    for ip in start..=end {
        let index = usize::try_from(ip).unwrap_or(0);
        if ip >= 0 && index < code.len() && stack_pos_after(local_data, index) == stack_level - 1 {
            found_ips.push(ip);
            found_parts.push(part.clone());
            return;
        }
    }
    for next in &next_parts {
        find_all_pops(
            local_data,
            code,
            stack_level,
            next,
            found_ips,
            found_parts,
            visited,
        );
    }
}

/// Real references of a part (Java `getRealRefs`:
/// refs with `start >= 0`).
#[must_use]
pub fn get_real_refs(part: &GraphPartRef) -> Vec<GraphPartRef> {
    part.borrow()
        .refs
        .iter()
        .filter(|reference| reference.borrow().start >= 0)
        .cloned()
        .collect()
}

/// Follows a saved selector read to its dispatch
/// (Java `findFinallySelectorSwitch`).
pub fn find_finally_selector_switch(
    graph: &GraphContext,
    code: &[Avm2Instruction],
    read_ip: i32,
    register: i32,
    all_parts: &[GraphPartRef],
) -> Option<GraphPartRef> {
    let read = code.get(usize::try_from(read_ip).unwrap_or(usize::MAX))?;
    if get_local_register_id(read) != Some(register) {
        return None;
    }
    let mut part = search_part(graph, read_ip, all_parts)?;
    let mut visited: Vec<GraphPartRef> = Vec::new();
    let mut ip = read_ip + 1;
    while !contains_part(&visited, &part) {
        visited.push(part.clone());
        let (end, next_parts) = {
            let borrowed = part.borrow();
            (borrowed.end, borrowed.next_parts.clone())
        };
        while ip <= end {
            let ins = code.get(usize::try_from(ip).unwrap_or(0))?;
            if is_opcode(ins, avm2_instructions::LookupSwitch) && ip == end {
                return Some(part.clone());
            }
            let allowed = is_opcode(ins, avm2_instructions::CoerceA)
                || is_opcode(ins, avm2_instructions::ConvertI)
                || (is_opcode(ins, avm2_instructions::Kill)
                    && ins.operands.first() == Some(&register))
                || is_opcode(ins, avm2_instructions::DebugLine)
                || is_opcode(ins, avm2_instructions::Label)
                || is_opcode(ins, avm2_instructions::Nop)
                || is_opcode(ins, avm2_instructions::Jump);
            if !allowed {
                return None;
            }
            ip += 1;
        }
        if next_parts.len() != 1 {
            return None;
        }
        part = next_parts[0].clone();
        ip = part.borrow().start;
    }
    None
}
