// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sxi8Ins.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::alchemy_type_ins::AlchemyTypeIns;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::alchemy_sign_extend_avm2_item::AlchemySignExtendAvm2Item;

/// Sxi8Ins instruction behavior (Java `Sxi8Ins`).
pub struct Sxi8Ins;

impl InsBehavior for Sxi8Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sxi8,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Sxi8,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        ctx.stack.push(Box::new(AlchemySignExtendAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            8,
        )));
    }

    #[allow(
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "Java (byte)/(short) narrowing sign-extends exactly as upstream"
    )]
    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let value = i32::from((pop_operand(lda).to_int32() & 0xff) as u8 as i8);
        lda.operand_stack
            .push(crate::flash::EcmaValue::Number(f64::from(value)));
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}

impl AlchemyTypeIns for Sxi8Ins {}
