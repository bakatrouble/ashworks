// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertOIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::type_item::TypeItem;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;

/// ConvertO instruction behavior (Java `ConvertOIns`).
pub struct ConvertOIns;

impl InsBehavior for ConvertOIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::ConvertO,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertO,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        let target_type = self
            .target_type(ctx)
            .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
        ctx.stack.push(Box::new(ConvertAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            value,
            target_type,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let obj = lda
            .operand_stack
            .last()
            .cloned()
            .unwrap_or(EcmaValue::Undefined);
        if matches!(obj, EcmaValue::Null) {
            return Err(crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException::new(1009, lda.is_debug()).base);
        }
        if matches!(obj, EcmaValue::Undefined) {
            return Err(crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException::new(1010, lda.is_debug()).base);
        }
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn target_type(
        &self,
        _ctx: &InsTranslateCtx,
    ) -> Option<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> {
        Some(Box::new(TypeItem::from_chain(
            crate::graph::dotted_chain::DottedChain::object(),
        )))
    }
}

impl super::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertOIns {}
