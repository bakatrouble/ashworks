// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewCatchIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;

/// NewCatch instruction behavior (Java `NewCatchIns`).
pub struct NewCatchIns;

impl InsBehavior for NewCatchIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::NewCatch,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewCatch,
            )
        })
    }

    #[allow(
        clippy::expect_used,
        reason = "Java indexes methodBody.exceptions directly (NPE on a missing body)"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let ex_info = usize::try_from(ctx.operand(0)).unwrap_or(0);
        // Java: localData.methodBody.exceptions[exInfo]
        // (panics upstream on a missing body/index; the
        // port expects the same precondition).
        let exception = ctx
            .method_body
            .as_ref()
            .and_then(|body| body.exceptions.get(ex_info).cloned())
            .expect("newcatch exception index in method body");
        ctx.stack.push(Box::new(ExceptionAvm2Item::new(exception)));
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
