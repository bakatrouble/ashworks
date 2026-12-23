// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorJumps.java`
//! (jump threading through jump/if targets).
//!
//! Documented deviation: a referrer
//! sitting exactly at an exception `to_offset`
//! (the try-exit jump) is never threaded.
//! Java threads it (its `exceptionMismatch`
//! guard only checks range membership) and
//! Java's translate handles the resulting
//! merged catch-tail topology; the ported
//! try assembly drops the preceding if-block
//! statement there (in the sample SWF,
//! `CharacterControl.setBreastFrame_l` `gotoAndStop` loss,
//! verified against Java FFDec output). Skipping only loses the
//! optimization; semantics preserved.

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;
use crate::graph::graph_source_item::GraphSourceItem;

fn exception_mismatch(body: &MethodBody, source_addr: i64, target_addr: i64) -> bool {
    body.exceptions.iter().any(|exception| {
        let start = i64::from(exception.from_offset);
        let end = i64::from(exception.to_offset);
        let source_match = source_addr >= start && source_addr < end;
        let target_match = target_addr >= start && target_addr < end;
        source_match != target_match
    })
}

/// Threads jumps through intermediate
/// jump/if instructions (Java
/// `avm2CodeRemoveTraps`).
pub fn avm2_code_remove_traps(code: &mut Avm2Code, body: &mut MethodBody) {
    let exception_starts: Vec<i32> = body
        .exceptions
        .iter()
        .map(|exception| {
            code.adr2pos_nearest(i64::from(exception.from_offset), true)
                .unwrap_or(i32::try_from(code.code.len()).unwrap_or(i32::MAX))
        })
        .collect();

    loop {
        let mut found = false;
        let refs = code.compute_code_predecessors(body);
        for i in 0..code.code.len() {
            if code.code[i].definition.code != op::Jump {
                continue;
            }
            let ins = &code.code[i];
            let src_addr = ins.get_address();
            let target_addr = ins.get_target_address();
            if exception_mismatch(body, src_addr, target_addr) {
                continue;
            }
            if exception_starts.contains(&i32::try_from(i).unwrap_or(i32::MAX)) {
                continue;
            }
            let Some(referrers) = refs.get(&i32::try_from(i).unwrap_or(i32::MAX)).cloned() else {
                continue;
            };
            for referrer in referrers {
                if referrer < 0 {
                    continue;
                }
                let referrer_usize = usize::try_from(referrer).unwrap_or(usize::MAX);
                let Some(src_ins) = code.code.get(referrer_usize) else {
                    continue;
                };
                let src_code = src_ins.definition.code;
                let is_jump = src_code == op::Jump;
                let is_if = is_if_type(src_code) && referrer_usize + 1 != i;
                if !is_jump && !is_if {
                    continue;
                }
                let referrer_addr = src_ins.get_address();
                if exception_mismatch(body, referrer_addr, target_addr) {
                    continue;
                }
                //  guard (see module doc):
                // never thread the try-exit jump.
                if body
                    .exceptions
                    .iter()
                    .any(|exception| i64::from(exception.to_offset) == referrer_addr)
                {
                    continue;
                }
                let bytes_length = i64::from(src_ins.get_bytes_length());
                let old_op = src_ins.operands.first().copied().unwrap_or(0);
                let new_op =
                    i32::try_from(target_addr - (referrer_addr + bytes_length)).unwrap_or(i32::MAX);
                if new_op != old_op {
                    code.code[referrer_usize].set_target_offset(new_op);
                    found = true;
                }
            }
        }
        code.remove_dead_code(body);
        if !found {
            break;
        }
    }
}
