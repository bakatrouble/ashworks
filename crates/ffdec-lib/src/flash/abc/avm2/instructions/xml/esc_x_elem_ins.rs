// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.EscXElemIns.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::pop_operand;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;

/// EscXElemIns instruction behavior (Java `EscXElemIns`).
pub struct EscXElemIns;

impl InsBehavior for EscXElemIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::EscXElem,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::EscXElem,
            )
        })
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java: toString(pop) (escape is a todo
        // upstream), push result.
        let value = pop_operand(lda);
        lda.operand_stack
            .push(EcmaValue::Str(value.to_string_value()));
        Ok(true)
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        ctx.stack.push(Box::new(EscapeXElemAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
