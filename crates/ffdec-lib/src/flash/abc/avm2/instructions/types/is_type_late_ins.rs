// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.IsTypeLateIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;

/// IsTypeLate instruction behavior (Java `IsTypeLateIns`).
pub struct IsTypeLateIns;

impl InsBehavior for IsTypeLateIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::IsTypeLate,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::IsTypeLate,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let type_item = ctx.pop_required();
        let value = ctx.pop_required();
        ctx.stack.push(Box::new(IsTypeAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            type_item,
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
