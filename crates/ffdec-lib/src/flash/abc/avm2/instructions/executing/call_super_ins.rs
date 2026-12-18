// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallSuperIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::executing_helpers::multiname_stack_extra;
use super::super::ins_behavior::{
    InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
};

use crate::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

/// CallSuper instruction behavior (Java `CallSuperIns`).
pub struct CallSuperIns;

impl InsBehavior for CallSuperIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::CallSuper,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallSuper,
            )
        })
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let multiname_index = ctx.operand(0);
        let arg_count = ctx.checked_arg_count(ctx.operand(1));
        let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for _ in 0..arg_count.max(0) {
            args.insert(0, ctx.pop_required());
        }
        let multiname = resolve_multiname_translate(ctx, true, multiname_index);
        let receiver = ctx.pop_required();
        ctx.stack.push(Box::new(CallSuperAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            false,
            receiver,
            Box::new(multiname),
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
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        let arg_count = ins.get_param_as_long(constants, 1);
        for _ in 0..arg_count.max(0) {
            lda.operand_stack.pop();
        }
        resolve_multiname_lda(lda, constants, multiname_index);
        lda.operand_stack.pop();
        lda.operand_stack
            .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
        Ok(true)
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&abc::structured::Abc>) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        ins.operands.get(1).copied().unwrap_or(0) + 1 + multiname_stack_extra(abc, multiname_index)
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
