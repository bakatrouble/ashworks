// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ApplyTypeIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;

/// ApplyType instruction behavior (Java `ApplyTypeIns`).
pub struct ApplyTypeIns;

impl InsBehavior for ApplyTypeIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::ApplyType,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::ApplyType,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let arg_count = ctx.checked_arg_count(ctx.operand(0));
        let mut params: Vec<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> = Vec::new();
        for _ in 0..arg_count {
            params.push(ctx.pop_required());
        }
        params.reverse();
        let object = ctx.pop_required();
        ctx.stack.push(Box::new(ApplyTypeAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            object,
            params,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let count = usize::try_from(ins.operands.first().copied().unwrap_or(0)).unwrap_or(0);
        for _ in 0..count {
            let _ = pop_operand(lda);
        }
        Ok(false)
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        ins.operands.first().copied().unwrap_or(0) + 1
    }
}
