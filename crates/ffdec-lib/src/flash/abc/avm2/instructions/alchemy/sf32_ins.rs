// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sf32Ins.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_range_error_exception::Avm2RangeErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::alchemy_type_ins::AlchemyTypeIns;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item;

/// Sf32Ins instruction behavior (Java `Sf32Ins`).
pub struct Sf32Ins;

impl InsBehavior for Sf32Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sf32,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Sf32,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let ofs = ctx.pop_required();
        let value = ctx.pop_required();
        ctx.stack.add_to_output(Box::new(AlchemyStoreAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            ofs,
            "f".to_string(),
            32,
        )));
    }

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
        // Upstream discards the value (todo: set domain
        // memory); the conversion pop is preserved.
        let _value = pop_operand(lda).to_number();
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }
}

impl AlchemyTypeIns for Sf32Ins {}
