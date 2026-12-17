// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.arithmetic.AddIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;

/// Add instruction behavior (Java `AddIns`).
pub struct AddIns;

impl InsBehavior for AddIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Add,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Add,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let v2 = ctx.pop_required();
        let v1 = ctx.pop_required();
        ctx.stack.push(Box::new(AddAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            v1,
            v2,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let right = pop_operand(lda);
        let left = pop_operand(lda);
        if matches!(left, EcmaValue::Str(_)) || matches!(right, EcmaValue::Str(_)) {
            lda.operand_stack.push(EcmaValue::Str(format!(
                "{}{}",
                left.to_string_value(),
                right.to_string_value()
            )));
        } else {
            lda.operand_stack
                .push(EcmaValue::Number(left.to_number() + right.to_number()));
        }
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
