// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewArrayIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::flash::ecma::array_type::ArrayType;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;

/// NewArray instruction behavior (Java `NewArrayIns`).
pub struct NewArrayIns;

impl InsBehavior for NewArrayIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::NewArray,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewArray,
            )
        })
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java NewArrayIns.execute: 0 args pushes
        // EMPTY_ARRAY (6e-112); other counts report
        // not-executed upstream (`//TODO: moar`).
        if ins.operands.first().copied().unwrap_or(0) == 0 {
            lda.operand_stack
                .push(EcmaValue::Array(ArrayType::empty_array()));
            return Ok(true);
        }
        Ok(false)
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let arg_count = ctx.checked_arg_count(ctx.operand(0));
        let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for _ in 0..arg_count.max(0) {
            let item = ctx.pop_required();
            // No PopItems in this loop (upstream comment).
            if item.as_any().downcast_ref::<PopItem>().is_some() {
                let ins_rc = ctx.ins_rc();
                let line = ctx.line_start_instruction.clone();
                ctx.stack
                    .push(Box::new(NullAvm2Item::new(Some(ins_rc), line)));
                return;
            }
            args.insert(0, item);
        }
        ctx.stack.push(Box::new(NewArrayAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            args,
        )));
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        ins.operands.first().copied().unwrap_or(0)
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
