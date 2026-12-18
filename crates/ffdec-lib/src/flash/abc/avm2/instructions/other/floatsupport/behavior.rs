// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `other/floatsupport`; dispatch delegates to the grouped body modules.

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

/// `other/floatsupport` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatsupportBehavior {
    /// `ConvertF4Ins` (Java `ConvertF4Ins`).
    ConvertF4Ins,
    /// `ConvertFIns` (Java `ConvertFIns`).
    ConvertFIns,
    /// `Lf32x4Ins` (Java `Lf32x4Ins`).
    Lf32x4Ins,
    /// `PushFloat4Ins` (Java `PushFloat4Ins`).
    PushFloat4Ins,
    /// `PushFloatIns` (Java `PushFloatIns`).
    PushFloatIns,
    /// `Sf32x4Ins` (Java `Sf32x4Ins`).
    Sf32x4Ins,
    /// `UnPlusIns` (Java `UnPlusIns`).
    UnPlusIns,
}

impl InsBehavior for FloatsupportBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.definition(),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.definition(),
            Self::Lf32x4Ins => super::lf32x4_ins::Lf32x4Ins.definition(),
            Self::PushFloat4Ins => super::push_float4_ins::PushFloat4Ins.definition(),
            Self::PushFloatIns => super::push_float_ins::PushFloatIns.definition(),
            Self::Sf32x4Ins => super::sf32x4_ins::Sf32x4Ins.definition(),
            Self::UnPlusIns => super::un_plus_ins::UnPlusIns.definition(),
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
            Self::Lf32x4Ins | Self::Sf32x4Ins | Self::UnPlusIns => Ok(false),
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.execute(lda, constants, ins),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.execute(lda, constants, ins),
            Self::PushFloat4Ins => {
                super::push_float4_ins::PushFloat4Ins.execute(lda, constants, ins)
            }
            Self::PushFloatIns => super::push_float_ins::PushFloatIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::Sf32x4Ins => self.definition().stack_pop,
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.stack_pop_count(ins, abc),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.stack_pop_count(ins, abc),
            Self::Lf32x4Ins => super::lf32x4_ins::Lf32x4Ins.stack_pop_count(ins, abc),
            Self::PushFloat4Ins => super::push_float4_ins::PushFloat4Ins.stack_pop_count(ins, abc),
            Self::PushFloatIns => super::push_float_ins::PushFloatIns.stack_pop_count(ins, abc),
            Self::UnPlusIns => super::un_plus_ins::UnPlusIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::Sf32x4Ins => self.definition().stack_push,
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.stack_push_count(ins, abc),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.stack_push_count(ins, abc),
            Self::Lf32x4Ins => super::lf32x4_ins::Lf32x4Ins.stack_push_count(ins, abc),
            Self::PushFloat4Ins => super::push_float4_ins::PushFloat4Ins.stack_push_count(ins, abc),
            Self::PushFloatIns => super::push_float_ins::PushFloatIns.stack_push_count(ins, abc),
            Self::UnPlusIns => super::un_plus_ins::UnPlusIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn target_type(&self, ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        match self {
            Self::Lf32x4Ins
            | Self::PushFloat4Ins
            | Self::PushFloatIns
            | Self::Sf32x4Ins
            | Self::UnPlusIns => None,
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.target_type(ctx),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.target_type(ctx),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::Sf32x4Ins | Self::UnPlusIns => (),
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.translate(ctx),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.translate(ctx),
            Self::Lf32x4Ins => super::lf32x4_ins::Lf32x4Ins.translate(ctx),
            Self::PushFloat4Ins => super::push_float4_ins::PushFloat4Ins.translate(ctx),
            Self::PushFloatIns => super::push_float_ins::PushFloatIns.translate(ctx),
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
            Self::UnPlusIns => default_verify(&self.definition(), lda, constants, ins),
            Self::ConvertF4Ins => super::convert_f4_ins::ConvertF4Ins.verify(lda, constants, ins),
            Self::ConvertFIns => super::convert_f_ins::ConvertFIns.verify(lda, constants, ins),
            Self::Lf32x4Ins => super::lf32x4_ins::Lf32x4Ins.verify(lda, constants, ins),
            Self::PushFloat4Ins => {
                super::push_float4_ins::PushFloat4Ins.verify(lda, constants, ins)
            }
            Self::PushFloatIns => super::push_float_ins::PushFloatIns.verify(lda, constants, ins),
            Self::Sf32x4Ins => super::sf32x4_ins::Sf32x4Ins.verify(lda, constants, ins),
        }
    }
}

impl
    crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns
    for FloatsupportBehavior
{
}
