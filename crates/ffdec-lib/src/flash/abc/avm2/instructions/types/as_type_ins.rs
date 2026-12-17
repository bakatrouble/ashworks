// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.AsTypeIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;

/// AsType instruction behavior (Java `AsTypeIns`).
pub struct AsTypeIns;

impl InsBehavior for AsTypeIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::AsType,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::AsType,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        ctx.stack.push(Box::new(AsTypeAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            Box::new(FullMultinameAvm2Item::new_no_name(
                false,
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                ctx.operand(0),
                Some(
                    ctx.local_data
                        .constants_avm2
                        .as_deref()
                        .map_or_else(String::new, |c| {
                            c.multiname_get_name(
                                ctx.operand(0),
                                &ctx.local_data.used_deobfuscations,
                                &[],
                                true,
                                true,
                            )
                        }),
                ),
            )),
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let _ = pop_operand(lda);
        // Java AsTypeIns.execute (:54-62) pushes
        // NotCompileTime.INSTANCE.
        lda.operand_stack
            .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }
}
