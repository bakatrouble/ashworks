// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallStaticIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::executing_helpers::method_name_of;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

/// CallStatic instruction behavior (Java `CallStaticIns`).
pub struct CallStaticIns;

impl InsBehavior for CallStaticIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::CallStatic,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallStatic,
            )
        })
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let method_index = ctx.operand(0);
        let arg_count = ctx.checked_arg_count(ctx.operand(1));
        let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for _ in 0..arg_count.max(0) {
            args.insert(0, ctx.pop_required());
        }
        let receiver = ctx.pop_required();
        let method_name = method_name_of(ctx, method_index);
        ctx.stack.push(Box::new(CallStaticAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            receiver,
            method_name,
            args,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java pushes NotCompileTime.INSTANCE and returns
        // true (see CallIns.execute).
        let arg_count = ins.get_param_as_long(constants, 1);
        for _ in 0..arg_count.max(0) {
            lda.operand_stack.pop();
        }
        lda.operand_stack.pop();
        lda.operand_stack
            .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
        Ok(true)
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        ins.operands.get(1).copied().unwrap_or(0) + 1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
