// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetOuterScopeIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::dotted_chain::DottedChain;

/// GetOuterScope instruction behavior (Java
/// `GetOuterScopeIns`).
pub struct GetOuterScopeIns;

impl InsBehavior for GetOuterScopeIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetOuterScope,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetOuterScope,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let index = ctx.operand(0);
        // Java `scopeStack.get(index)` throws
        // IndexOutOfBoundsException out of range; the
        // port degrades to undefined (see
        // `GetScopeObjectIns`, FLEX-245).
        let Some(item) = ctx
            .scope_stack
            .items()
            .get(usize::try_from(index).unwrap_or(usize::MAX))
            .map(|item| item.clone_box())
        else {
            ctx.stack.push(Box::new(UndefinedAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
            )));
            return;
        };
        if let Some(this_item) = item.as_any().downcast_ref::<ThisAvm2Item>()
            && this_item.class_name.as_ref() == Some(&DottedChain::from_parts(&["global"]))
        {
            ctx.stack.push(Box::new(GlobalAvm2Item::new(None, None)));
            return;
        }
        ctx.stack.push(item);
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
