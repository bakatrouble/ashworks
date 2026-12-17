// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.DXNSLateIns.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::pop_operand;

use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;

/// DXNSLate instruction behavior (Java `DXNSLateIns`).
pub struct DxnsLateIns;

impl InsBehavior for DxnsLateIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::DXNSLate,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::DXNSLate,
            )
        })
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java prints the popped value to stdout (side
        // effect not ported).
        let _ = pop_operand(lda);
        Ok(true)
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let xmlns = ctx.pop_required();
        ctx.stack.add_to_output(Box::new(DefaultXmlNamespace::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            xmlns,
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
