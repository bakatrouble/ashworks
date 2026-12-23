// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorGroupParts.java`:
//! merges jump parts by moving the block before a
//! singly-referenced jump target to the target.
//! Java does not call this remover from
//! `AVM2Code.removeTraps` (test-only upstream);
//! it ends by running the Jumps remover.
//!
//! Documented deviations:
//! - Moved instructions are cloned (Java moves the
//!   same objects; port clone stance).
//! - A failed jump-target resolution skips the
//!   instruction (Java propagates the conversion
//!   failure from `adr2pos`).

use std::collections::HashMap;

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;

/// Java `realRefs` (AVM2DeobfuscatorGroupParts.java:196-204):
/// predecessors at non-negative positions.
fn real_refs(refs: &HashMap<i32, Vec<i32>>, ip: i32) -> i32 {
    refs.get(&ip).map_or(0, |preds| {
        i32::try_from(preds.iter().filter(|pred| **pred >= 0).count()).unwrap_or(i32::MAX)
    })
}

/// Removes dead code and merges jump parts (Java
/// `avm2CodeRemoveTraps`).
pub fn avm2_code_remove_traps(code: &mut Avm2Code, body: &mut MethodBody) {
    code.remove_dead_code(body);
    let mut refs = code.compute_code_predecessors(body);
    let mut i: i32 = 0;
    while i >= 0 && i < i32::try_from(code.code.len()).unwrap_or(i32::MAX) {
        let index = usize::try_from(i).unwrap_or(0);
        let is_jump = code.code[index].definition.code == op::Jump;
        if is_jump {
            let target_addr = code.code[index].get_target_address();
            if let Ok(target_ip) = code.adr2pos(target_addr)
                && real_refs(&refs, target_ip) == 1
            {
                let mut start_ip: i32 = 0;
                for j in (0..=i).rev() {
                    let j_index = usize::try_from(j).unwrap_or(0);
                    let start_code = code.code[j_index].definition.code;
                    if j < i && (is_if_type(start_code) || start_code == op::LookupSwitch) {
                        start_ip = j + 1;
                        break;
                    }
                    let src_addr = code.pos2adr(j);
                    let mut exception_mismatch = false;
                    for exception in &body.exceptions {
                        let start = i64::from(exception.from_offset);
                        let end = i64::from(exception.to_offset);
                        let source_match = src_addr >= start && src_addr < end;
                        let target_match = target_addr >= start && target_addr < end;
                        if source_match != target_match {
                            exception_mismatch = true;
                            break;
                        }
                    }
                    if exception_mismatch {
                        start_ip = j + 1;
                        break;
                    } else if real_refs(&refs, j) > 1 {
                        start_ip = j;
                        break;
                    }
                }
                if start_ip < i {
                    let mut moved = Vec::new();
                    for _ in start_ip..i {
                        let start_index = usize::try_from(start_ip).unwrap_or(0);
                        moved.push(code.code[start_index].dup());
                        code.remove_instruction(start_ip, Some(body));
                    }
                    let moved_len = i32::try_from(moved.len()).unwrap_or(i32::MAX);
                    let mut new_target_ip = target_ip;
                    if target_ip > i {
                        // Forward jump: the moved block shifts
                        // the target back by its size.
                        new_target_ip -= moved_len;
                    }
                    for (offset, instruction) in moved.into_iter().enumerate() {
                        let offset = i32::try_from(offset).unwrap_or(i32::MAX);
                        code.insert_instruction(new_target_ip + offset, instruction, Some(body));
                    }
                    i = -1;
                    refs = code.compute_code_predecessors(body);
                }
            }
        }
        i += 1;
    }
    super::jumps::avm2_code_remove_traps(code, body);
}
