// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.FindPropertyStrictIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::executing_helpers::multiname_stack_extra;
use super::super::ins_behavior::resolve_multiname_translate;

use super::super::ins_behavior::resolve_multiname_lda;

use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;

/// FindPropertyStrictIns instruction behavior (Java `FindPropertyStrictIns`).
pub struct FindPropertyStrictIns;

impl InsBehavior for FindPropertyStrictIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::FindPropertyStrict,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::FindPropertyStrict,
            )
        })
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java FindPropertyStrictIns.execute (:53-61):
        // resolve the multiname, push
        // NotCompileTime.INSTANCE, return true.
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        resolve_multiname_lda(lda, constants, multiname_index);
        lda.operand_stack
            .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
        Ok(true)
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let multiname_index = ctx.operand(0);
        let multiname = resolve_multiname_translate(ctx, true, multiname_index);
        ctx.stack.push(Box::new(FindPropertyAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            Box::new(multiname),
        )));
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&abc::structured::Abc>) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        multiname_stack_extra(abc, multiname_index)
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
