// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfFalseIns.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::if_type_ins::IfTypeIns;
use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

/// IfFalse instruction behavior (Java `IfFalseIns`).
pub struct IfFalseIns;

impl InsBehavior for IfFalseIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::IfFalse,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfFalse,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let v1 = ctx.pop_required();
        let ins_rc: Rc<dyn GraphSourceItem> = ctx.ins_rc();
        ctx.stack.push(v1.invert(Some(ins_rc)));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let value = pop_operand(lda);
        if !value.to_boolean() {
            lda.jump = Some(ins.get_param_as_long(constants, 0));
        }
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}

impl IfTypeIns for IfFalseIns {
    // Java translateInverted body is commented out upstream (no-op).
}
