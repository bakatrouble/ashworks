// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.arithmetic.MultiplyIIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use crate::flash::abc::avm2::instructions::ins_behavior::{
    InsBehavior, InsTranslateCtx, pop_operand,
};
use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;

/// Multiply-int instruction behavior (Java `MultiplyIIns`).
pub struct MultiplyIIns;

impl InsBehavior for MultiplyIIns {
    fn definition(&self) -> InstructionDefinition {
        crate::flash::abc::avm2::instructions::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::MultiplyI,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::MultiplyI,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let (v2, right_ir) = ctx.pop_entry_required();
        let (v1, left_ir) = ctx.pop_entry_required();
        ctx.push_binary_auto(
            crate::ir::BinOp::Mul,
            left_ir,
            right_ir,
            crate::graph::item_arena::alloc_current(Box::new(MultiplyAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
            ))),
        );
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let right = pop_operand(lda).to_int32();
        let left = pop_operand(lda).to_int32();
        lda.operand_stack
            .push(EcmaValue::Number(f64::from(left.wrapping_mul(right))));
        Ok(true)
    }

    fn stack_pop_count(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        2
    }

    fn stack_push_count(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        1
    }
}
