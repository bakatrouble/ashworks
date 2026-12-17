// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PopIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

/// Pop instruction behavior (Java `PopIns`).
pub struct PopIns;

impl InsBehavior for PopIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Pop,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Pop,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let top = ctx.pop_required();
        let any = top.as_any();
        if any.downcast_ref::<crate::graph::model::any_item::AnyItem>().is_some()
            || any.downcast_ref::<crate::graph::mark_item::MarkItem>().is_some()
            || any.downcast_ref::<crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item>().is_some()
        {
            return;
        }
        ctx.stack.add_to_output(top);
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let _ = pop_operand(lda);
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }
}
