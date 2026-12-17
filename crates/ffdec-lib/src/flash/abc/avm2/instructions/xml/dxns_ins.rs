// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.DXNSIns.java`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;

/// DXNS instruction behavior (Java `DXNSIns`).
pub struct DxnsIns;

impl InsBehavior for DxnsIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::DXNS,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::DXNS,
            )
        })
    }

    fn execute(
        &self,
        _lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        // Java prints "Set default XML space ..." to
        // stdout (side effect not ported); the string
        // lookup itself is preserved.
        let str_index = i32::try_from(ins.get_param_as_long(constants, 0)).unwrap_or(0);
        let _ = constants.get_string(str_index);
        Ok(true)
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        // FIXME upstream: search namespace. The string
        // comes from the constant pool (empty when no
        // pool is wired; Java NPEs then).
        let value = ctx
            .local_data
            .constants_avm2
            .as_ref()
            .map_or_else(String::new, |constants| {
                constants.get_string(ctx.operand(0))
            });
        ctx.stack.add_to_output(Box::new(DefaultXmlNamespace::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            Box::new(StringAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
            )),
        )));
    }
}
