// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.CoerceSIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::type_item::TypeItem;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;

/// CoerceS instruction behavior (Java `CoerceSIns`).
pub struct CoerceSIns;

impl InsBehavior for CoerceSIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::CoerceS,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::CoerceS,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        let target_type = self
            .target_type(ctx)
            .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
        ctx.stack.push(Box::new(CoerceAvm2Item::new(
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
        let mut value = pop_operand(lda);
        if matches!(value, EcmaValue::Undefined) {
            value = EcmaValue::Null;
        }
        if matches!(value, EcmaValue::Null) {
            lda.operand_stack.push(value);
        } else {
            lda.operand_stack
                .push(EcmaValue::Str(value.to_string_value()));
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
        Some(Box::new(TypeItem::string()))
    }
}

impl super::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for CoerceSIns {}
