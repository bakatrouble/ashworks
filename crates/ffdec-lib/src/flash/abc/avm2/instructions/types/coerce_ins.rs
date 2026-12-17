// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.CoerceIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;

/// Coerce instruction behavior (Java `CoerceIns`).
pub struct CoerceIns;

impl InsBehavior for CoerceIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Coerce,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Coerce,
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
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        if constants
            .get_multiname(ins.operands.first().copied().unwrap_or(0))
            .is_none()
        {
            return Err(crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException::new(1034, lda.is_debug()).base);
        }
        let mut value = pop_operand(lda);
        if matches!(value, EcmaValue::Undefined) {
            value = EcmaValue::Null;
        }
        match value {
            EcmaValue::Number(_)
            | EcmaValue::Bool(_)
            | EcmaValue::Object(_)
            | EcmaValue::Array(_) => {
                lda.operand_stack
                    .push(EcmaValue::Str(value.to_string_value()));
            }
            // Java CoerceIns OBJECT arm pushes the value
            // unchanged; NotCompileTime's EcmaType is OBJECT.
            // Decimal128's EcmaType is OBJECT (push arm);
            // Float4 is FLOAT4 -> Java default throw arm.
            EcmaValue::Null
            | EcmaValue::Str(_)
            | EcmaValue::NotCompileTime(_)
            | EcmaValue::Decimal(_) => {
                lda.operand_stack.push(value);
            }
            EcmaValue::Undefined | EcmaValue::Float4(_) => {
                return Err(crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException::new(1034, lda.is_debug()).base);
            }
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
        ctx: &InsTranslateCtx,
    ) -> Option<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> {
        let constants = ctx.local_data.constants_avm2.as_deref()?;
        crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type(
            constants,
            &ctx.local_data.used_deobfuscations,
            ctx.operand(0),
        )
    }
}

impl super::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for CoerceIns {}
