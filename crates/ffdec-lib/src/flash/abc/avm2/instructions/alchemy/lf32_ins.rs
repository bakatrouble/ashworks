// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Lf32Ins.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_range_error_exception::Avm2RangeErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::alchemy_type_ins::AlchemyTypeIns;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::alchemy_load_avm2_item::AlchemyLoadAvm2Item;

/// Lf32Ins instruction behavior (Java `Lf32Ins`).
pub struct Lf32Ins;

impl InsBehavior for Lf32Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Lf32,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Lf32,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let ofs = ctx.pop_required();
        ctx.stack.push(Box::new(AlchemyLoadAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            ofs,
            "f".to_string(),
            32,
        )));
    }

    #[allow(
        clippy::cast_possible_wrap,
        reason = "Java domain-memory byte is signed; widening to double matches upstream"
    )]
    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let addr = pop_operand(lda).to_int32();
        let domain_memory = lda.get_domain_memory();
        if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
            return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
        }
        // Upstream reads a single (signed Java) byte as
        // double for every load width (todo upstream).
        let byte = i32::from(domain_memory[usize::try_from(addr).unwrap_or(0)] as i8);
        lda.operand_stack
            .push(crate::flash::EcmaValue::Number(f64::from(byte)));
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}

impl AlchemyTypeIns for Lf32Ins {}
