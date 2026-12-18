// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `other/decimalsupport`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::default_verify;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;
use abc::structured::Abc;

/// `other/decimalsupport` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalsupportBehavior {
    /// `AddPIns` (Java `AddPIns`).
    AddPIns,
    /// `ConvertMIns` (Java `ConvertMIns`).
    ConvertMIns,
    /// `ConvertMPIns` (Java `ConvertMPIns`).
    ConvertMPIns,
    /// `DecLocalPIns` (Java `DecLocalPIns`).
    DecLocalPIns,
    /// `DecrementPIns` (Java `DecrementPIns`).
    DecrementPIns,
    /// `DividePIns` (Java `DividePIns`).
    DividePIns,
    /// `IncLocalPIns` (Java `IncLocalPIns`).
    IncLocalPIns,
    /// `IncrementPIns` (Java `IncrementPIns`).
    IncrementPIns,
    /// `ModuloPIns` (Java `ModuloPIns`).
    ModuloPIns,
    /// `MultiplyPIns` (Java `MultiplyPIns`).
    MultiplyPIns,
    /// `NegatePIns` (Java `NegatePIns`).
    NegatePIns,
    /// `PushDecimalIns` (Java `PushDecimalIns`).
    PushDecimalIns,
    /// `PushDNanIns` (Java `PushDNanIns`).
    PushDNanIns,
    /// `SubtractPIns` (Java `SubtractPIns`).
    SubtractPIns,
}

impl InsBehavior for DecimalsupportBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::AddPIns => super::add_p_ins::AddPIns.definition(),
            Self::ConvertMIns => super::convert_m_ins::ConvertMIns.definition(),
            Self::ConvertMPIns => super::convert_mp_ins::ConvertMPIns.definition(),
            Self::DecLocalPIns => super::dec_local_p_ins::DecLocalPIns.definition(),
            Self::DecrementPIns => super::decrement_p_ins::DecrementPIns.definition(),
            Self::DividePIns => super::divide_p_ins::DividePIns.definition(),
            Self::IncLocalPIns => super::inc_local_p_ins::IncLocalPIns.definition(),
            Self::IncrementPIns => super::increment_p_ins::IncrementPIns.definition(),
            Self::ModuloPIns => super::modulo_p_ins::ModuloPIns.definition(),
            Self::MultiplyPIns => super::multiply_p_ins::MultiplyPIns.definition(),
            Self::NegatePIns => super::negate_p_ins::NegatePIns.definition(),
            Self::PushDecimalIns => super::push_decimal_ins::PushDecimalIns.definition(),
            Self::PushDNanIns => super::push_dnan_ins::PushDNanIns.definition(),
            Self::SubtractPIns => super::subtract_p_ins::SubtractPIns.definition(),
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
            Self::AddPIns
            | Self::ConvertMIns
            | Self::ConvertMPIns
            | Self::DecLocalPIns
            | Self::DecrementPIns
            | Self::DividePIns
            | Self::IncLocalPIns
            | Self::IncrementPIns
            | Self::ModuloPIns
            | Self::MultiplyPIns
            | Self::NegatePIns
            | Self::SubtractPIns => Ok(false),
            Self::PushDecimalIns => {
                super::push_decimal_ins::PushDecimalIns.execute(lda, constants, ins)
            }
            Self::PushDNanIns => super::push_dnan_ins::PushDNanIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::AddPIns
            | Self::DividePIns
            | Self::ModuloPIns
            | Self::MultiplyPIns
            | Self::SubtractPIns => self.definition().stack_pop,
            Self::ConvertMIns => super::convert_m_ins::ConvertMIns.stack_pop_count(ins, abc),
            Self::ConvertMPIns => super::convert_mp_ins::ConvertMPIns.stack_pop_count(ins, abc),
            Self::DecLocalPIns => super::dec_local_p_ins::DecLocalPIns.stack_pop_count(ins, abc),
            Self::DecrementPIns => super::decrement_p_ins::DecrementPIns.stack_pop_count(ins, abc),
            Self::IncLocalPIns => super::inc_local_p_ins::IncLocalPIns.stack_pop_count(ins, abc),
            Self::IncrementPIns => super::increment_p_ins::IncrementPIns.stack_pop_count(ins, abc),
            Self::NegatePIns => super::negate_p_ins::NegatePIns.stack_pop_count(ins, abc),
            Self::PushDecimalIns => {
                super::push_decimal_ins::PushDecimalIns.stack_pop_count(ins, abc)
            }
            Self::PushDNanIns => super::push_dnan_ins::PushDNanIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::AddPIns
            | Self::DividePIns
            | Self::ModuloPIns
            | Self::MultiplyPIns
            | Self::SubtractPIns => self.definition().stack_push,
            Self::ConvertMIns => super::convert_m_ins::ConvertMIns.stack_push_count(ins, abc),
            Self::ConvertMPIns => super::convert_mp_ins::ConvertMPIns.stack_push_count(ins, abc),
            Self::DecLocalPIns => super::dec_local_p_ins::DecLocalPIns.stack_push_count(ins, abc),
            Self::DecrementPIns => super::decrement_p_ins::DecrementPIns.stack_push_count(ins, abc),
            Self::IncLocalPIns => super::inc_local_p_ins::IncLocalPIns.stack_push_count(ins, abc),
            Self::IncrementPIns => super::increment_p_ins::IncrementPIns.stack_push_count(ins, abc),
            Self::NegatePIns => super::negate_p_ins::NegatePIns.stack_push_count(ins, abc),
            Self::PushDecimalIns => {
                super::push_decimal_ins::PushDecimalIns.stack_push_count(ins, abc)
            }
            Self::PushDNanIns => super::push_dnan_ins::PushDNanIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn target_type(&self, ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        match self {
            Self::AddPIns
            | Self::DecLocalPIns
            | Self::DecrementPIns
            | Self::DividePIns
            | Self::IncLocalPIns
            | Self::IncrementPIns
            | Self::ModuloPIns
            | Self::MultiplyPIns
            | Self::NegatePIns
            | Self::PushDecimalIns
            | Self::PushDNanIns
            | Self::SubtractPIns => None,
            Self::ConvertMIns => super::convert_m_ins::ConvertMIns.target_type(ctx),
            Self::ConvertMPIns => super::convert_mp_ins::ConvertMPIns.target_type(ctx),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::AddPIns => super::add_p_ins::AddPIns.translate(ctx),
            Self::ConvertMIns => super::convert_m_ins::ConvertMIns.translate(ctx),
            Self::ConvertMPIns => super::convert_mp_ins::ConvertMPIns.translate(ctx),
            Self::DecLocalPIns => super::dec_local_p_ins::DecLocalPIns.translate(ctx),
            Self::DecrementPIns => super::decrement_p_ins::DecrementPIns.translate(ctx),
            Self::DividePIns => super::divide_p_ins::DividePIns.translate(ctx),
            Self::IncLocalPIns => super::inc_local_p_ins::IncLocalPIns.translate(ctx),
            Self::IncrementPIns => super::increment_p_ins::IncrementPIns.translate(ctx),
            Self::ModuloPIns => super::modulo_p_ins::ModuloPIns.translate(ctx),
            Self::MultiplyPIns => super::multiply_p_ins::MultiplyPIns.translate(ctx),
            Self::NegatePIns => super::negate_p_ins::NegatePIns.translate(ctx),
            Self::PushDecimalIns => super::push_decimal_ins::PushDecimalIns.translate(ctx),
            Self::PushDNanIns => super::push_dnan_ins::PushDNanIns.translate(ctx),
            Self::SubtractPIns => super::subtract_p_ins::SubtractPIns.translate(ctx),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn verify(
        &self,
        lda: &LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<(), Avm2VerifyErrorException> {
        match self {
            Self::AddPIns => super::add_p_ins::AddPIns.verify(lda, constants, ins),
            Self::ConvertMIns => super::convert_m_ins::ConvertMIns.verify(lda, constants, ins),
            Self::ConvertMPIns => super::convert_mp_ins::ConvertMPIns.verify(lda, constants, ins),
            Self::DecLocalPIns => super::dec_local_p_ins::DecLocalPIns.verify(lda, constants, ins),
            Self::DecrementPIns => {
                super::decrement_p_ins::DecrementPIns.verify(lda, constants, ins)
            }
            Self::DividePIns => super::divide_p_ins::DividePIns.verify(lda, constants, ins),
            Self::IncLocalPIns => super::inc_local_p_ins::IncLocalPIns.verify(lda, constants, ins),
            Self::IncrementPIns => {
                super::increment_p_ins::IncrementPIns.verify(lda, constants, ins)
            }
            Self::ModuloPIns => super::modulo_p_ins::ModuloPIns.verify(lda, constants, ins),
            Self::MultiplyPIns => super::multiply_p_ins::MultiplyPIns.verify(lda, constants, ins),
            Self::NegatePIns => super::negate_p_ins::NegatePIns.verify(lda, constants, ins),
            Self::PushDecimalIns => {
                super::push_decimal_ins::PushDecimalIns.verify(lda, constants, ins)
            }
            Self::PushDNanIns => super::push_dnan_ins::PushDNanIns.verify(lda, constants, ins),
            Self::SubtractPIns => super::subtract_p_ins::SubtractPIns.verify(lda, constants, ins),
        }
    }
}

impl
    crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns
    for DecimalsupportBehavior
{
}
