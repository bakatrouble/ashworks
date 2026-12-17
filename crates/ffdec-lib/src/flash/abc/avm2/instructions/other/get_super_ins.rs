// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetSuperIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::executing_helpers::multiname_stack_extra;
use super::super::ins_behavior::resolve_multiname_translate;
use super::get_property_ins::resolve_property_type;

use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;

/// GetSuper instruction behavior (Java `GetSuperIns`).
pub struct GetSuperIns;

impl InsBehavior for GetSuperIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetSuper,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetSuper,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let multiname_index = ctx.operand(0);
        let multiname = resolve_multiname_translate(ctx, true, multiname_index);
        let obj = ctx.pop_required();
        let resolution = resolve_property_type(ctx, obj.as_ref(), &multiname);
        ctx.stack.push(Box::new(GetSuperAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            obj,
            Box::new(multiname),
            Some(resolution.type_item),
            Some(resolution.call_type),
            resolution.is_static,
        )));
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&abc::structured::Abc>) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        1 + multiname_stack_extra(abc, multiname_index)
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
