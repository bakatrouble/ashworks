// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetScopeObjectIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

/// GetScopeObject instruction behavior (Java
/// `GetScopeObjectIns`).
pub struct GetScopeObjectIns;

impl InsBehavior for GetScopeObjectIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetScopeObject,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetScopeObject,
            )
        })
    }

    #[allow(
        clippy::expect_used,
        reason = "Java localScopeStack.get(index) throws on out-of-range index"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let index = ctx.operand(0);
        let item = ctx
            .local_scope_stack
            .items()
            .get(usize::try_from(index).unwrap_or(usize::MAX))
            .map(|item| item.clone_box())
            .expect("scope object index in local scope stack");
        ctx.stack.push(item);
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
