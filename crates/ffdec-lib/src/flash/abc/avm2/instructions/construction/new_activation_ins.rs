// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewActivationIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;

/// NewActivation instruction behavior (Java
/// `NewActivationIns`).
pub struct NewActivationIns;

impl InsBehavior for NewActivationIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::NewActivation,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewActivation,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        ctx.stack.push(Box::new(NewActivationAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
        )));
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
