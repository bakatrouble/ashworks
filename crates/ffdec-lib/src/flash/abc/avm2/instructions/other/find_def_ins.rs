// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.FindDefIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::find_def_avm2_item::FindDefAvm2Item;

/// FindDef instruction behavior (Java `FindDefIns`).
pub struct FindDefIns;

impl InsBehavior for FindDefIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::FindDef,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::FindDef,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let multiname_index = ctx.operand(0);
        // Java passes the Multiname object; the port
        // item stores the index (documented mapping).
        ctx.stack.push(Box::new(FindDefAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            multiname_index,
        )));
    }

    fn scope_stack_delta(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&abc::structured::Abc>,
    ) -> i32 {
        // Multiname may not be runtime (upstream).
        1
    }
}
