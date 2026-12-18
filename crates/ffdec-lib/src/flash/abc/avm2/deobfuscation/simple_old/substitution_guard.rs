// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-256 substitution guard (split from
//! `execute` for the layout gate): a static
//! register value may only substitute a
//! getlocal when no other setlocal to the same
//! register sits between the inline assignment
//! and the getlocal in code order. See
//! `execute` module doc for the rationale.

use std::collections::HashMap;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::graph_source_item::GraphSourceItem;

use super::{is_set_local, register_id};

/// Inline-setlocal positions by register for
/// one `execute_instructions` run.
pub(super) struct SubstitutionGuard {
    inline_setlocal_pos: HashMap<i32, usize>,
}

impl SubstitutionGuard {
    pub(super) fn new(code: &Avm2Code, inline_ins: &[Avm2Instruction]) -> Self {
        Self {
            inline_setlocal_pos: inline_ins
                .iter()
                .filter(|candidate| is_set_local(candidate.definition.code))
                .filter_map(|candidate| {
                    code.code
                        .iter()
                        .position(|ins| {
                            ins.get_address() == candidate.get_address()
                                && ins.definition.code == candidate.definition.code
                        })
                        .map(|pos| (register_id(candidate), pos))
                })
                .collect(),
        }
    }

    /// Whether substituting `reg` at code
    /// position `at` is allowed (no intervening
    /// reassignment since the inline setlocal).
    pub(super) fn allowed(&self, code: &Avm2Code, reg: i32, at: usize) -> bool {
        let Some(&ipos) = self.inline_setlocal_pos.get(&reg) else {
            return true;
        };
        if at <= ipos {
            return false;
        }
        code.code.get(ipos + 1..at).is_some_and(|range| {
            !range
                .iter()
                .any(|ins| is_set_local(ins.definition.code) && register_id(ins) == reg)
        })
    }
}
