// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfStrictEqIns.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::if_type_ins::IfTypeIns;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;

/// IfStrictEqIns instruction behavior (Java `IfStrictEqIns`).
pub struct IfStrictEqIns;

impl InsBehavior for IfStrictEqIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictEq,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictEq,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let v2 = ctx.pop_required();
        let v1 = ctx.pop_required();
        ctx.stack.push(Box::new(StrictEqAvm2Item::new(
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
        if crate::flash::ecma::ecma_strict_equals(&left, &right) {
            lda.jump = Some(ins.get_param_as_long(constants, 0));
        }
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }
}

impl IfTypeIns for IfStrictEqIns {
    fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
        let v2 = ctx.pop_required();
        let v1 = ctx.pop_required();
        ctx.stack.push(Box::new(StrictNeqAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            v1,
            v2,
        )));
    }
}
