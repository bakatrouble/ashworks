// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.ReturnValueIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::pop_operand;

use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

/// ReturnValue instruction behavior (Java
/// `ReturnValueIns`).
pub struct ReturnValueIns;

impl InsBehavior for ReturnValueIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::ReturnValue,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::ReturnValue,
            )
        })
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        lda.return_value = Some(pop_operand(lda));
        Ok(true)
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let mut value = ctx.pop_required();
        // Some local register left out (try..finally).
        if let Some(set_local) = value.as_any().downcast_ref::<SetLocalAvm2Item>()
            && let Some(inner) = set_local.base().value.as_ref().map(|item| item.clone_box())
        {
            value = inner;
        }
        ctx.stack.add_to_output(Box::new(ReturnValueAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            Some(value),
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn is_exit_instruction(&self) -> bool {
        true
    }
}
