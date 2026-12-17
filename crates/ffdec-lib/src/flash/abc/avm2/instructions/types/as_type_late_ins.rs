// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.AsTypeLateIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;

/// AsTypeLate instruction behavior (Java `AsTypeLateIns`).
pub struct AsTypeLateIns;

impl InsBehavior for AsTypeLateIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::AsTypeLate,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::AsTypeLate,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let cls = ctx.pop_required();
        let value = ctx.pop_required();
        ctx.stack.push(Box::new(AsTypeAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            cls,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java AsTypeLateIns.execute (:51-59) pushes
        // NotCompileTime.INSTANCE.
        let _ = pop_operand(lda);
        lda.operand_stack
            .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }
}
