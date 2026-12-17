// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.IsTypeIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;

/// IsType instruction behavior (Java `IsTypeIns`).
pub struct IsTypeIns;

impl InsBehavior for IsTypeIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::IsType,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::IsType,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        ctx.stack.push(Box::new(IsTypeAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            Box::new(FullMultinameAvm2Item::new_no_name(
                false,
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                ctx.operand(0),
                Some(
                    ctx.local_data
                        .constants_avm2
                        .as_deref()
                        .map_or_else(String::new, |c| {
                            c.multiname_get_name(
                                ctx.operand(0),
                                &ctx.local_data.used_deobfuscations,
                                &[],
                                true,
                                true,
                            )
                        }),
                ),
            )),
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
