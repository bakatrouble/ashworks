// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `localregs`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `localregs` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalregsBehavior {
    /// `DecLocalIIns` (Java `DecLocalIIns`).
    DecLocalIIns,
    /// `DecLocalIns` (Java `DecLocalIns`).
    DecLocalIns,
    /// `GetLocal0Ins` (Java `GetLocal0Ins`).
    GetLocal0Ins,
    /// `GetLocal1Ins` (Java `GetLocal1Ins`).
    GetLocal1Ins,
    /// `GetLocal2Ins` (Java `GetLocal2Ins`).
    GetLocal2Ins,
    /// `GetLocal3Ins` (Java `GetLocal3Ins`).
    GetLocal3Ins,
    /// `GetLocalIns` (Java `GetLocalIns`).
    GetLocalIns,
    /// `IncLocalIIns` (Java `IncLocalIIns`).
    IncLocalIIns,
    /// `IncLocalIns` (Java `IncLocalIns`).
    IncLocalIns,
    /// `KillIns` (Java `KillIns`).
    KillIns,
    /// `SetLocal0Ins` (Java `SetLocal0Ins`).
    SetLocal0Ins,
    /// `SetLocal1Ins` (Java `SetLocal1Ins`).
    SetLocal1Ins,
    /// `SetLocal2Ins` (Java `SetLocal2Ins`).
    SetLocal2Ins,
    /// `SetLocal3Ins` (Java `SetLocal3Ins`).
    SetLocal3Ins,
    /// `SetLocalIns` (Java `SetLocalIns`).
    SetLocalIns,
}

impl InsBehavior for LocalregsBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::DecLocalIIns => super::dec_local_i_ins::DecLocalIIns.definition(),
            Self::DecLocalIns => super::dec_local_ins::DecLocalIns.definition(),
            Self::GetLocal0Ins => super::get_local0_ins::GetLocal0Ins.definition(),
            Self::GetLocal1Ins => super::get_local1_ins::GetLocal1Ins.definition(),
            Self::GetLocal2Ins => super::get_local2_ins::GetLocal2Ins.definition(),
            Self::GetLocal3Ins => super::get_local3_ins::GetLocal3Ins.definition(),
            Self::GetLocalIns => super::get_local_ins::GetLocalIns.definition(),
            Self::IncLocalIIns => super::inc_local_i_ins::IncLocalIIns.definition(),
            Self::IncLocalIns => super::inc_local_ins::IncLocalIns.definition(),
            Self::KillIns => super::kill_ins::KillIns.definition(),
            Self::SetLocal0Ins => super::set_local0_ins::SetLocal0Ins.definition(),
            Self::SetLocal1Ins => super::set_local1_ins::SetLocal1Ins.definition(),
            Self::SetLocal2Ins => super::set_local2_ins::SetLocal2Ins.definition(),
            Self::SetLocal3Ins => super::set_local3_ins::SetLocal3Ins.definition(),
            Self::SetLocalIns => super::set_local_ins::SetLocalIns.definition(),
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
            Self::GetLocal0Ins
            | Self::GetLocal1Ins
            | Self::GetLocal2Ins
            | Self::GetLocal3Ins
            | Self::GetLocalIns
            | Self::KillIns
            | Self::SetLocal0Ins
            | Self::SetLocal1Ins
            | Self::SetLocal2Ins
            | Self::SetLocal3Ins
            | Self::SetLocalIns => Ok(false),
            Self::DecLocalIIns => super::dec_local_i_ins::DecLocalIIns.execute(lda, constants, ins),
            Self::DecLocalIns => super::dec_local_ins::DecLocalIns.execute(lda, constants, ins),
            Self::IncLocalIIns => super::inc_local_i_ins::IncLocalIIns.execute(lda, constants, ins),
            Self::IncLocalIns => super::inc_local_ins::IncLocalIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::DecLocalIIns => super::dec_local_i_ins::DecLocalIIns.translate(ctx),
            Self::DecLocalIns => super::dec_local_ins::DecLocalIns.translate(ctx),
            Self::GetLocal0Ins => super::get_local0_ins::GetLocal0Ins.translate(ctx),
            Self::GetLocal1Ins => super::get_local1_ins::GetLocal1Ins.translate(ctx),
            Self::GetLocal2Ins => super::get_local2_ins::GetLocal2Ins.translate(ctx),
            Self::GetLocal3Ins => super::get_local3_ins::GetLocal3Ins.translate(ctx),
            Self::GetLocalIns => super::get_local_ins::GetLocalIns.translate(ctx),
            Self::IncLocalIIns => super::inc_local_i_ins::IncLocalIIns.translate(ctx),
            Self::IncLocalIns => super::inc_local_ins::IncLocalIns.translate(ctx),
            Self::KillIns => super::kill_ins::KillIns.translate(ctx),
            Self::SetLocal0Ins => super::set_local0_ins::SetLocal0Ins.translate(ctx),
            Self::SetLocal1Ins => super::set_local1_ins::SetLocal1Ins.translate(ctx),
            Self::SetLocal2Ins => super::set_local2_ins::SetLocal2Ins.translate(ctx),
            Self::SetLocal3Ins => super::set_local3_ins::SetLocal3Ins.translate(ctx),
            Self::SetLocalIns => super::set_local_ins::SetLocalIns.translate(ctx),
        }
    }
}

impl super::super::localregs::get_local_type_ins::GetLocalTypeIns for LocalregsBehavior {
    fn register_id(&self, ins: &Avm2Instruction) -> i32 {
        match self {
            Self::GetLocal0Ins => super::get_local0_ins::GetLocal0Ins.register_id(ins),
            Self::GetLocal1Ins => super::get_local1_ins::GetLocal1Ins.register_id(ins),
            Self::GetLocal2Ins => super::get_local2_ins::GetLocal2Ins.register_id(ins),
            Self::GetLocal3Ins => super::get_local3_ins::GetLocal3Ins.register_id(ins),
            Self::GetLocalIns => super::get_local_ins::GetLocalIns.register_id(ins),
            _ => ins.operands.first().copied().unwrap_or(0),
        }
    }
}

impl super::super::localregs::set_local_type_ins::SetLocalTypeIns for LocalregsBehavior {
    fn register_id(&self, ins: &Avm2Instruction) -> i32 {
        match self {
            Self::SetLocal0Ins => super::set_local0_ins::SetLocal0Ins.register_id(ins),
            Self::SetLocal1Ins => super::set_local1_ins::SetLocal1Ins.register_id(ins),
            Self::SetLocal2Ins => super::set_local2_ins::SetLocal2Ins.register_id(ins),
            Self::SetLocal3Ins => super::set_local3_ins::SetLocal3Ins.register_id(ins),
            Self::SetLocalIns => super::set_local_ins::SetLocalIns.register_id(ins),
            _ => ins.operands.first().copied().unwrap_or(0),
        }
    }
}
