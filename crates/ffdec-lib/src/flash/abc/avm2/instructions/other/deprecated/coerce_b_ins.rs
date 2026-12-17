// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.deprecated.CoerceBIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::super::ins_behavior::{InsBehavior, InsTranslateCtx};
use super::super::super::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

use super::super::super::ins_behavior::pop_operand;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

/// CoerceBIns instruction behavior (Java `CoerceBIns`).
pub struct CoerceBIns;

impl InsBehavior for CoerceBIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::CoerceB,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::CoerceB,
            )
        })
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let value = pop_operand(lda).to_boolean();
        lda.operand_stack.push(EcmaValue::Bool(value));
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        Some(Box::new(TypeItem::boolean()))
    }
}

impl CoerceOrConvertTypeIns for CoerceBIns {}
