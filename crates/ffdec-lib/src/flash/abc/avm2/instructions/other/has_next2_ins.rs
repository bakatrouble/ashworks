// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.HasNext2Ins.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::type_item::TypeItem;

/// HasNext2 instruction behavior (Java `HasNext2Ins`).
pub struct HasNext2Ins;

impl InsBehavior for HasNext2Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::HasNext2,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::HasNext2,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let object_reg = ctx.operand(0);
        let index_reg = ctx.operand(1);
        let computed_index = ctx.local_regs.get(&index_reg).map(|item| item.clone_box());
        let computed_object = ctx.local_regs.get(&object_reg).map(|item| item.clone_box());
        ctx.stack.push(Box::new(HasNextAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            Some(Box::new(LocalRegAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                index_reg,
                computed_index,
                Some(TypeItem::unbounded_boxed()),
            ))),
            Some(Box::new(LocalRegAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                object_reg,
                computed_object,
                Some(TypeItem::unbounded_boxed()),
            ))),
        )));
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
