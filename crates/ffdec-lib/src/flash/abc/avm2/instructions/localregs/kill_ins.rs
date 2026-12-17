// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.KillIns`
//! (translate is an empty override upstream).

use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

/// Kill instruction behavior (Java `KillIns`).
pub struct KillIns;

impl InsBehavior for KillIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Kill,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Kill,
            )
        })
    }

    fn translate(&self, _ctx: &mut InsTranslateCtx) {
        // kill local register (no-op upstream)
    }
}
