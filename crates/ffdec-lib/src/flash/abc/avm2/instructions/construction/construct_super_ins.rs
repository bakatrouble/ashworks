// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.ConstructSuperIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

/// ConstructSuper instruction behavior (Java
/// `ConstructSuperIns`).
pub struct ConstructSuperIns;

impl InsBehavior for ConstructSuperIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::ConstructSuper,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConstructSuper,
            )
        })
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let arg_count = ctx.checked_arg_count(ctx.operand(0));
        let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for _ in 0..arg_count.max(0) {
            args.insert(0, ctx.pop_required());
        }
        let obj = ctx.pop_required();
        ctx.stack
            .add_to_output(Box::new(ConstructSuperAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                obj,
                args,
            )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java pops via `passArguments.set(i, pop())`
        // (throws IndexOutOfBoundsException when
        // argCount > 0, as in ConstructIns) then pops the
        // object and pushes nothing. Pops are preserved;
        // the executed flag mirrors the no-throw path.
        let arg_count = ins.get_param_as_long(constants, 0);
        for _ in 0..arg_count.max(0) {
            lda.operand_stack.pop();
        }
        lda.operand_stack.pop();
        Ok(arg_count == 0)
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        ins.operands.first().copied().unwrap_or(0) + 1
    }
}
