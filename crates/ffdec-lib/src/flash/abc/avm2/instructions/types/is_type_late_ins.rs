// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.IsTypeLateIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::instructions::avm2_instructions::IsTypeLate;
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;
use crate::graph::item_arena::alloc_current;

/// IsTypeLate instruction behavior (Java `IsTypeLateIns`).
pub struct IsTypeLateIns;

impl InsBehavior for IsTypeLateIns {
    fn definition(&self) -> InstructionDefinition {
        instruction_set_at(IsTypeLate)
            .cloned()
            .unwrap_or_else(|| InstructionDefinition::unknown(IsTypeLate))
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let (type_item, _type_item_ir) = ctx.pop_entry_required();
        let (value, _value_ir) = ctx.pop_entry_required();
        ctx.stack.push_auto(
            alloc_current(Box::new(IsTypeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
                type_item,
            ))),
            &ctx.local_data.shared,
            &ctx.local_data.state,
            crate::ir::Dialect::As3,
        );
    }

    fn stack_pop_count(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        2
    }

    fn stack_push_count(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        1
    }
}
