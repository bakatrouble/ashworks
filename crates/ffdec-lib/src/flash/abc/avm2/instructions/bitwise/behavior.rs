// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `bitwise`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `bitwise` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitwiseBehavior {
    /// `BitAndIns` (Java `BitAndIns`).
    BitAndIns,
    /// `BitNotIns` (Java `BitNotIns`).
    BitNotIns,
    /// `BitOrIns` (Java `BitOrIns`).
    BitOrIns,
    /// `BitXorIns` (Java `BitXorIns`).
    BitXorIns,
    /// `LShiftIns` (Java `LShiftIns`).
    LShiftIns,
    /// `RShiftIns` (Java `RShiftIns`).
    RShiftIns,
    /// `URShiftIns` (Java `URShiftIns`).
    URShiftIns,
}

impl InsBehavior for BitwiseBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::BitAndIns => super::bit_and_ins::BitAndIns.definition(),
            Self::BitNotIns => super::bit_not_ins::BitNotIns.definition(),
            Self::BitOrIns => super::bit_or_ins::BitOrIns.definition(),
            Self::BitXorIns => super::bit_xor_ins::BitXorIns.definition(),
            Self::LShiftIns => super::lshift_ins::LShiftIns.definition(),
            Self::RShiftIns => super::rshift_ins::RShiftIns.definition(),
            Self::URShiftIns => super::urshift_ins::URShiftIns.definition(),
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
            Self::BitAndIns => super::bit_and_ins::BitAndIns.execute(lda, constants, ins),
            Self::BitNotIns => super::bit_not_ins::BitNotIns.execute(lda, constants, ins),
            Self::BitOrIns => super::bit_or_ins::BitOrIns.execute(lda, constants, ins),
            Self::BitXorIns => super::bit_xor_ins::BitXorIns.execute(lda, constants, ins),
            Self::LShiftIns => super::lshift_ins::LShiftIns.execute(lda, constants, ins),
            Self::RShiftIns => super::rshift_ins::RShiftIns.execute(lda, constants, ins),
            Self::URShiftIns => super::urshift_ins::URShiftIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::BitAndIns => super::bit_and_ins::BitAndIns.stack_pop_count(ins, abc),
            Self::BitNotIns => super::bit_not_ins::BitNotIns.stack_pop_count(ins, abc),
            Self::BitOrIns => super::bit_or_ins::BitOrIns.stack_pop_count(ins, abc),
            Self::BitXorIns => super::bit_xor_ins::BitXorIns.stack_pop_count(ins, abc),
            Self::LShiftIns => super::lshift_ins::LShiftIns.stack_pop_count(ins, abc),
            Self::RShiftIns => super::rshift_ins::RShiftIns.stack_pop_count(ins, abc),
            Self::URShiftIns => super::urshift_ins::URShiftIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::BitAndIns => super::bit_and_ins::BitAndIns.stack_push_count(ins, abc),
            Self::BitNotIns => super::bit_not_ins::BitNotIns.stack_push_count(ins, abc),
            Self::BitOrIns => super::bit_or_ins::BitOrIns.stack_push_count(ins, abc),
            Self::BitXorIns => super::bit_xor_ins::BitXorIns.stack_push_count(ins, abc),
            Self::LShiftIns => super::lshift_ins::LShiftIns.stack_push_count(ins, abc),
            Self::RShiftIns => super::rshift_ins::RShiftIns.stack_push_count(ins, abc),
            Self::URShiftIns => super::urshift_ins::URShiftIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::BitAndIns => super::bit_and_ins::BitAndIns.translate(ctx),
            Self::BitNotIns => super::bit_not_ins::BitNotIns.translate(ctx),
            Self::BitOrIns => super::bit_or_ins::BitOrIns.translate(ctx),
            Self::BitXorIns => super::bit_xor_ins::BitXorIns.translate(ctx),
            Self::LShiftIns => super::lshift_ins::LShiftIns.translate(ctx),
            Self::RShiftIns => super::rshift_ins::RShiftIns.translate(ctx),
            Self::URShiftIns => super::urshift_ins::URShiftIns.translate(ctx),
        }
    }
}
