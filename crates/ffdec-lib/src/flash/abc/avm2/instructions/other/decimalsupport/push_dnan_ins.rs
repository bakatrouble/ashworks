// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.PushDNanIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::super::ins_behavior::executing_helpers::verify_no_flash_player;
use super::super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;

/// PushDNan instruction behavior (Java `PushDNanIns`).
pub struct PushDNanIns;

impl InsBehavior for PushDNanIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::PushDNan,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushDNan,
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
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java pushes Decimal128.NaN (no port EcmaValue
        // variant); the numeric NaN is the stand-in.
        lda.operand_stack
            .push(crate::flash::EcmaValue::Number(f64::NAN));
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        ctx.stack.push(Box::new(DNanAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
        )));
    }
}
