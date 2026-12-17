// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfNLtIns.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::if_type_ins::IfTypeIns;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;

/// IfNLtIns instruction behavior (Java `IfNLtIns`).
pub struct IfNLtIns;

impl InsBehavior for IfNLtIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::IfNLt,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfNLt,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let v2 = ctx.pop_required();
        let v1 = ctx.pop_required();
        ctx.stack.push(Box::new(GeAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            v1,
            v2,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let right = pop_operand(lda);
        let left = pop_operand(lda);
        let cmp = crate::flash::ecma::ecma_compare(&left, &right);
        if cmp.is_none() || cmp != Some(-1) {
            lda.jump = Some(ins.get_param_as_long(constants, 0));
        }
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }
}

impl IfTypeIns for IfNLtIns {
    fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
        let v2 = ctx.pop_required();
        let v1 = ctx.pop_required();
        ctx.stack.push(Box::new(LtAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            v1,
            v2,
        )));
    }
}
