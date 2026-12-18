// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `types`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;
use abc::structured::Abc;

/// `types` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypesBehavior {
    /// `ApplyTypeIns` (Java `ApplyTypeIns`).
    ApplyTypeIns,
    /// `AsTypeIns` (Java `AsTypeIns`).
    AsTypeIns,
    /// `AsTypeLateIns` (Java `AsTypeLateIns`).
    AsTypeLateIns,
    /// `CoerceAIns` (Java `CoerceAIns`).
    CoerceAIns,
    /// `CoerceIns` (Java `CoerceIns`).
    CoerceIns,
    /// `CoerceOIns` (Java `CoerceOIns`).
    CoerceOIns,
    /// `CoerceSIns` (Java `CoerceSIns`).
    CoerceSIns,
    /// `ConvertBIns` (Java `ConvertBIns`).
    ConvertBIns,
    /// `ConvertDIns` (Java `ConvertDIns`).
    ConvertDIns,
    /// `ConvertIIns` (Java `ConvertIIns`).
    ConvertIIns,
    /// `ConvertOIns` (Java `ConvertOIns`).
    ConvertOIns,
    /// `ConvertSIns` (Java `ConvertSIns`).
    ConvertSIns,
    /// `ConvertUIns` (Java `ConvertUIns`).
    ConvertUIns,
    /// `InstanceOfIns` (Java `InstanceOfIns`).
    InstanceOfIns,
    /// `IsTypeIns` (Java `IsTypeIns`).
    IsTypeIns,
    /// `IsTypeLateIns` (Java `IsTypeLateIns`).
    IsTypeLateIns,
    /// `TypeOfIns` (Java `TypeOfIns`).
    TypeOfIns,
}

impl InsBehavior for TypesBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::ApplyTypeIns => super::apply_type_ins::ApplyTypeIns.definition(),
            Self::AsTypeIns => super::as_type_ins::AsTypeIns.definition(),
            Self::AsTypeLateIns => super::as_type_late_ins::AsTypeLateIns.definition(),
            Self::CoerceAIns => super::coerce_a_ins::CoerceAIns.definition(),
            Self::CoerceIns => super::coerce_ins::CoerceIns.definition(),
            Self::CoerceOIns => super::coerce_o_ins::CoerceOIns.definition(),
            Self::CoerceSIns => super::coerce_s_ins::CoerceSIns.definition(),
            Self::ConvertBIns => super::convert_b_ins::ConvertBIns.definition(),
            Self::ConvertDIns => super::convert_d_ins::ConvertDIns.definition(),
            Self::ConvertIIns => super::convert_i_ins::ConvertIIns.definition(),
            Self::ConvertOIns => super::convert_o_ins::ConvertOIns.definition(),
            Self::ConvertSIns => super::convert_s_ins::ConvertSIns.definition(),
            Self::ConvertUIns => super::convert_u_ins::ConvertUIns.definition(),
            Self::InstanceOfIns => super::instance_of_ins::InstanceOfIns.definition(),
            Self::IsTypeIns => super::is_type_ins::IsTypeIns.definition(),
            Self::IsTypeLateIns => super::is_type_late_ins::IsTypeLateIns.definition(),
            Self::TypeOfIns => super::type_of_ins::TypeOfIns.definition(),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        match self {
            Self::InstanceOfIns | Self::IsTypeIns | Self::IsTypeLateIns => Ok(false),
            Self::ApplyTypeIns => super::apply_type_ins::ApplyTypeIns.execute(lda, constants, ins),
            Self::AsTypeIns => super::as_type_ins::AsTypeIns.execute(lda, constants, ins),
            Self::AsTypeLateIns => {
                super::as_type_late_ins::AsTypeLateIns.execute(lda, constants, ins)
            }
            Self::CoerceAIns => super::coerce_a_ins::CoerceAIns.execute(lda, constants, ins),
            Self::CoerceIns => super::coerce_ins::CoerceIns.execute(lda, constants, ins),
            Self::CoerceOIns => super::coerce_o_ins::CoerceOIns.execute(lda, constants, ins),
            Self::CoerceSIns => super::coerce_s_ins::CoerceSIns.execute(lda, constants, ins),
            Self::ConvertBIns => super::convert_b_ins::ConvertBIns.execute(lda, constants, ins),
            Self::ConvertDIns => super::convert_d_ins::ConvertDIns.execute(lda, constants, ins),
            Self::ConvertIIns => super::convert_i_ins::ConvertIIns.execute(lda, constants, ins),
            Self::ConvertOIns => super::convert_o_ins::ConvertOIns.execute(lda, constants, ins),
            Self::ConvertSIns => super::convert_s_ins::ConvertSIns.execute(lda, constants, ins),
            Self::ConvertUIns => super::convert_u_ins::ConvertUIns.execute(lda, constants, ins),
            Self::TypeOfIns => super::type_of_ins::TypeOfIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn is_not_compile_time_supported(&self) -> bool {
        match self {
            Self::ApplyTypeIns
            | Self::CoerceAIns
            | Self::CoerceIns
            | Self::CoerceOIns
            | Self::CoerceSIns
            | Self::ConvertBIns
            | Self::ConvertDIns
            | Self::ConvertIIns
            | Self::ConvertOIns
            | Self::ConvertSIns
            | Self::ConvertUIns
            | Self::InstanceOfIns
            | Self::IsTypeIns
            | Self::IsTypeLateIns
            | Self::TypeOfIns => false,
            Self::AsTypeIns => super::as_type_ins::AsTypeIns.is_not_compile_time_supported(),
            Self::AsTypeLateIns => {
                super::as_type_late_ins::AsTypeLateIns.is_not_compile_time_supported()
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::ApplyTypeIns => super::apply_type_ins::ApplyTypeIns.stack_pop_count(ins, abc),
            Self::AsTypeIns => super::as_type_ins::AsTypeIns.stack_pop_count(ins, abc),
            Self::AsTypeLateIns => super::as_type_late_ins::AsTypeLateIns.stack_pop_count(ins, abc),
            Self::CoerceAIns => super::coerce_a_ins::CoerceAIns.stack_pop_count(ins, abc),
            Self::CoerceIns => super::coerce_ins::CoerceIns.stack_pop_count(ins, abc),
            Self::CoerceOIns => super::coerce_o_ins::CoerceOIns.stack_pop_count(ins, abc),
            Self::CoerceSIns => super::coerce_s_ins::CoerceSIns.stack_pop_count(ins, abc),
            Self::ConvertBIns => super::convert_b_ins::ConvertBIns.stack_pop_count(ins, abc),
            Self::ConvertDIns => super::convert_d_ins::ConvertDIns.stack_pop_count(ins, abc),
            Self::ConvertIIns => super::convert_i_ins::ConvertIIns.stack_pop_count(ins, abc),
            Self::ConvertOIns => super::convert_o_ins::ConvertOIns.stack_pop_count(ins, abc),
            Self::ConvertSIns => super::convert_s_ins::ConvertSIns.stack_pop_count(ins, abc),
            Self::ConvertUIns => super::convert_u_ins::ConvertUIns.stack_pop_count(ins, abc),
            Self::InstanceOfIns => super::instance_of_ins::InstanceOfIns.stack_pop_count(ins, abc),
            Self::IsTypeIns => super::is_type_ins::IsTypeIns.stack_pop_count(ins, abc),
            Self::IsTypeLateIns => super::is_type_late_ins::IsTypeLateIns.stack_pop_count(ins, abc),
            Self::TypeOfIns => super::type_of_ins::TypeOfIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::ApplyTypeIns => super::apply_type_ins::ApplyTypeIns.stack_push_count(ins, abc),
            Self::AsTypeIns => super::as_type_ins::AsTypeIns.stack_push_count(ins, abc),
            Self::AsTypeLateIns => {
                super::as_type_late_ins::AsTypeLateIns.stack_push_count(ins, abc)
            }
            Self::CoerceAIns => super::coerce_a_ins::CoerceAIns.stack_push_count(ins, abc),
            Self::CoerceIns => super::coerce_ins::CoerceIns.stack_push_count(ins, abc),
            Self::CoerceOIns => super::coerce_o_ins::CoerceOIns.stack_push_count(ins, abc),
            Self::CoerceSIns => super::coerce_s_ins::CoerceSIns.stack_push_count(ins, abc),
            Self::ConvertBIns => super::convert_b_ins::ConvertBIns.stack_push_count(ins, abc),
            Self::ConvertDIns => super::convert_d_ins::ConvertDIns.stack_push_count(ins, abc),
            Self::ConvertIIns => super::convert_i_ins::ConvertIIns.stack_push_count(ins, abc),
            Self::ConvertOIns => super::convert_o_ins::ConvertOIns.stack_push_count(ins, abc),
            Self::ConvertSIns => super::convert_s_ins::ConvertSIns.stack_push_count(ins, abc),
            Self::ConvertUIns => super::convert_u_ins::ConvertUIns.stack_push_count(ins, abc),
            Self::InstanceOfIns => super::instance_of_ins::InstanceOfIns.stack_push_count(ins, abc),
            Self::IsTypeIns => super::is_type_ins::IsTypeIns.stack_push_count(ins, abc),
            Self::IsTypeLateIns => {
                super::is_type_late_ins::IsTypeLateIns.stack_push_count(ins, abc)
            }
            Self::TypeOfIns => super::type_of_ins::TypeOfIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn target_type(&self, ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        match self {
            Self::ApplyTypeIns
            | Self::AsTypeIns
            | Self::AsTypeLateIns
            | Self::InstanceOfIns
            | Self::IsTypeIns
            | Self::IsTypeLateIns
            | Self::TypeOfIns => None,
            Self::CoerceAIns => super::coerce_a_ins::CoerceAIns.target_type(ctx),
            Self::CoerceIns => super::coerce_ins::CoerceIns.target_type(ctx),
            Self::CoerceOIns => super::coerce_o_ins::CoerceOIns.target_type(ctx),
            Self::CoerceSIns => super::coerce_s_ins::CoerceSIns.target_type(ctx),
            Self::ConvertBIns => super::convert_b_ins::ConvertBIns.target_type(ctx),
            Self::ConvertDIns => super::convert_d_ins::ConvertDIns.target_type(ctx),
            Self::ConvertIIns => super::convert_i_ins::ConvertIIns.target_type(ctx),
            Self::ConvertOIns => super::convert_o_ins::ConvertOIns.target_type(ctx),
            Self::ConvertSIns => super::convert_s_ins::ConvertSIns.target_type(ctx),
            Self::ConvertUIns => super::convert_u_ins::ConvertUIns.target_type(ctx),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::ApplyTypeIns => super::apply_type_ins::ApplyTypeIns.translate(ctx),
            Self::AsTypeIns => super::as_type_ins::AsTypeIns.translate(ctx),
            Self::AsTypeLateIns => super::as_type_late_ins::AsTypeLateIns.translate(ctx),
            Self::CoerceAIns => super::coerce_a_ins::CoerceAIns.translate(ctx),
            Self::CoerceIns => super::coerce_ins::CoerceIns.translate(ctx),
            Self::CoerceOIns => super::coerce_o_ins::CoerceOIns.translate(ctx),
            Self::CoerceSIns => super::coerce_s_ins::CoerceSIns.translate(ctx),
            Self::ConvertBIns => super::convert_b_ins::ConvertBIns.translate(ctx),
            Self::ConvertDIns => super::convert_d_ins::ConvertDIns.translate(ctx),
            Self::ConvertIIns => super::convert_i_ins::ConvertIIns.translate(ctx),
            Self::ConvertOIns => super::convert_o_ins::ConvertOIns.translate(ctx),
            Self::ConvertSIns => super::convert_s_ins::ConvertSIns.translate(ctx),
            Self::ConvertUIns => super::convert_u_ins::ConvertUIns.translate(ctx),
            Self::InstanceOfIns => super::instance_of_ins::InstanceOfIns.translate(ctx),
            Self::IsTypeIns => super::is_type_ins::IsTypeIns.translate(ctx),
            Self::IsTypeLateIns => super::is_type_late_ins::IsTypeLateIns.translate(ctx),
            Self::TypeOfIns => super::type_of_ins::TypeOfIns.translate(ctx),
        }
    }
}

impl super::super::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for TypesBehavior {}
