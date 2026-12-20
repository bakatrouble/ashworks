// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.InitPropertyIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::handle::handle_set_property;

/// InitProperty instruction behavior (Java
/// `InitPropertyIns`).
pub struct InitPropertyIns;

impl InsBehavior for InitPropertyIns {
    fn definition(&self) -> InstructionDefinition {
        crate::flash::abc::avm2::instructions::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::InitProperty,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::InitProperty,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        handle_set_property(ctx, true);
    }

    fn stack_pop_count(
        &self,
        ins: &Avm2Instruction,
        abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        2 + super::super::super::ins_behavior::executing_helpers::multiname_stack_extra(
            abc,
            multiname_index,
        )
    }
}
