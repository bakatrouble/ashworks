// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.IsTypeLateIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;

/// IsTypeLate instruction behavior (Java `IsTypeLateIns`).
pub struct IsTypeLateIns;

impl InsBehavior for IsTypeLateIns {
    fn definition(&self) -> InstructionDefinition {
        crate::flash::abc::avm2::instructions::instruction_set_at(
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
        let (type_item, _type_item_ir) = ctx.pop_entry_required();
        let (value, _value_ir) = ctx.pop_entry_required();
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(IsTypeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    type_item,
                )),
            ))),
            ctx.local_data,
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
