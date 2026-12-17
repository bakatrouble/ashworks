// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetGlobalSlotIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::set_slot_ins::handle_set_slot;

use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;

/// SetGlobalSlot instruction behavior (Java
/// `SetGlobalSlotIns`, implements `SetTypeIns`).
pub struct SetGlobalSlotIns;

impl InsBehavior for SetGlobalSlotIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetGlobalSlot,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetGlobalSlot,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let slot_index = ctx.operand(0);
        ctx.stack.allow_swap(ctx.output);
        let value = ctx.pop_required();
        let obj = Box::new(GlobalAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
        )) as Box<dyn crate::graph::graph_target_item::GraphTargetItem>;
        handle_set_slot(ctx, slot_index, obj.as_ref(), value);
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
