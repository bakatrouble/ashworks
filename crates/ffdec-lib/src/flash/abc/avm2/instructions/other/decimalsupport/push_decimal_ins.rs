// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.PushDecimalIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::super::ins_behavior::executing_helpers::verify_no_flash_player;
use super::super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;

/// PushDecimal instruction behavior (Java
/// `PushDecimalIns`).
pub struct PushDecimalIns;

impl InsBehavior for PushDecimalIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::PushDecimal,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushDecimal,
            )
        })
    }
    fn verify(
        &self,
        lda: &LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<(), Avm2VerifyErrorException> {
        verify_no_flash_player(&self.definition(), lda, constants, ins)
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        lda.operand_stack.push(ins.get_param(constants, 0));
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.local_data.constants_avm2.as_ref().map_or_else(
            crate::flash::abc::types::decimal128::Decimal128::zero,
            |constants| constants.get_decimal128(ctx.operand(0)),
        );
        ctx.stack.push(Box::new(DecimalValueAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
        )));
    }
}
