// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetSlotIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::executing_helpers::{search_slot_name, slot_type_of};

use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;

/// GetSlot instruction behavior (Java `GetSlotIns`).
pub struct GetSlotIns;

impl InsBehavior for GetSlotIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetSlot,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetSlot,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let slot_index = ctx.operand(0);
        let obj_in_reg = ctx.pop_required();
        let mut obj = obj_in_reg.get_through_register();
        let (slot_name, real_obj) = search_slot_name(ctx, slot_index, obj.as_ref());
        if let Some(real_obj) = real_obj {
            obj = real_obj;
        }
        let slot_type = slot_type_of(ctx, slot_index, obj.as_ref());
        ctx.stack.push(Box::new(GetSlotAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            obj,
            obj_in_reg,
            slot_index,
            slot_name,
            Some(slot_type),
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
