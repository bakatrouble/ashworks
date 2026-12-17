// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetGlobalSlotIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::executing_helpers::{search_slot_name, slot_type_of};

use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;

/// GetGlobalSlot instruction behavior (Java
/// `GetGlobalSlotIns`).
pub struct GetGlobalSlotIns;

impl InsBehavior for GetGlobalSlotIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetGlobalSlot,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetGlobalSlot,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let slot_index = ctx.operand(0);
        let obj = GlobalAvm2Item::new(Some(ctx.ins_rc()), ctx.line_start_instruction.clone());
        let (slot_name, _real_obj) = search_slot_name(ctx, slot_index, &obj);
        let slot_type = slot_type_of(ctx, slot_index, &obj);
        ctx.stack.push(Box::new(GetSlotAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            Box::new(obj.clone()),
            Box::new(obj),
            slot_index,
            slot_name,
            Some(slot_type),
        )));
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
