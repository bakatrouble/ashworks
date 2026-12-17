// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PopScopeIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;

/// Pop-scope instruction behavior (Java `PopScopeIns`).
pub struct PopScopeIns;

impl InsBehavior for PopScopeIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::PopScope,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::PopScope,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let Some(scope) = ctx.local_scope_stack.pop() else {
            return;
        };
        if let Some(with_object) = scope.as_any().downcast_ref::<WithObjectAvm2Item>() {
            let inner_scope = with_object.scope.clone_box();
            ctx.stack.add_to_output(Box::new(WithEndAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                inner_scope,
            )));
        }
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        lda.scope_stack.pop();
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn scope_stack_delta(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&abc::structured::Abc>,
    ) -> i32 {
        -1
    }
}
