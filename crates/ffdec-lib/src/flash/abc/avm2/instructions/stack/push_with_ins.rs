// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushWithIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;

/// Push-with instruction behavior (Java `PushWithIns`).
pub struct PushWithIns;

impl InsBehavior for PushWithIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::PushWith,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushWith,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        let with_object = Box::new(WithObjectAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value.clone_box(),
        ));
        ctx.local_scope_stack.push(with_object);
        ctx.stack.add_to_output(Box::new(WithAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn scope_stack_delta(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&abc::structured::Abc>,
    ) -> i32 {
        1
    }
}
