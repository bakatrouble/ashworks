// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `arithmetic`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `arithmetic` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticBehavior {
    /// `AddIIns` (Java `AddIIns`).
    AddIIns,
    /// `AddIns` (Java `AddIns`).
    AddIns,
    /// `DecrementIIns` (Java `DecrementIIns`).
    DecrementIIns,
    /// `DecrementIns` (Java `DecrementIns`).
    DecrementIns,
    /// `DivideIns` (Java `DivideIns`).
    DivideIns,
    /// `IncrementIIns` (Java `IncrementIIns`).
    IncrementIIns,
    /// `IncrementIns` (Java `IncrementIns`).
    IncrementIns,
    /// `ModuloIns` (Java `ModuloIns`).
    ModuloIns,
    /// `MultiplyIIns` (Java `MultiplyIIns`).
    MultiplyIIns,
    /// `MultiplyIns` (Java `MultiplyIns`).
    MultiplyIns,
    /// `NegateIIns` (Java `NegateIIns`).
    NegateIIns,
    /// `NegateIns` (Java `NegateIns`).
    NegateIns,
    /// `NotIns` (Java `NotIns`).
    NotIns,
    /// `SubtractIIns` (Java `SubtractIIns`).
    SubtractIIns,
    /// `SubtractIns` (Java `SubtractIns`).
    SubtractIns,
}

impl InsBehavior for ArithmeticBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::AddIIns => super::add_i_ins::AddIIns.definition(),
            Self::AddIns => super::add_ins::AddIns.definition(),
            Self::DecrementIIns => super::decrement_i_ins::DecrementIIns.definition(),
            Self::DecrementIns => super::decrement_ins::DecrementIns.definition(),
            Self::DivideIns => super::divide_ins::DivideIns.definition(),
            Self::IncrementIIns => super::increment_i_ins::IncrementIIns.definition(),
            Self::IncrementIns => super::increment_ins::IncrementIns.definition(),
            Self::ModuloIns => super::modulo_ins::ModuloIns.definition(),
            Self::MultiplyIIns => super::multiply_i_ins::MultiplyIIns.definition(),
            Self::MultiplyIns => super::multiply_ins::MultiplyIns.definition(),
            Self::NegateIIns => super::negate_i_ins::NegateIIns.definition(),
            Self::NegateIns => super::negate_ins::NegateIns.definition(),
            Self::NotIns => super::not_ins::NotIns.definition(),
            Self::SubtractIIns => super::subtract_i_ins::SubtractIIns.definition(),
            Self::SubtractIns => super::subtract_ins::SubtractIns.definition(),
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
            Self::AddIIns => super::add_i_ins::AddIIns.execute(lda, constants, ins),
            Self::AddIns => super::add_ins::AddIns.execute(lda, constants, ins),
            Self::DecrementIIns => {
                super::decrement_i_ins::DecrementIIns.execute(lda, constants, ins)
            }
            Self::DecrementIns => super::decrement_ins::DecrementIns.execute(lda, constants, ins),
            Self::DivideIns => super::divide_ins::DivideIns.execute(lda, constants, ins),
            Self::IncrementIIns => {
                super::increment_i_ins::IncrementIIns.execute(lda, constants, ins)
            }
            Self::IncrementIns => super::increment_ins::IncrementIns.execute(lda, constants, ins),
            Self::ModuloIns => super::modulo_ins::ModuloIns.execute(lda, constants, ins),
            Self::MultiplyIIns => super::multiply_i_ins::MultiplyIIns.execute(lda, constants, ins),
            Self::MultiplyIns => super::multiply_ins::MultiplyIns.execute(lda, constants, ins),
            Self::NegateIIns => super::negate_i_ins::NegateIIns.execute(lda, constants, ins),
            Self::NegateIns => super::negate_ins::NegateIns.execute(lda, constants, ins),
            Self::NotIns => super::not_ins::NotIns.execute(lda, constants, ins),
            Self::SubtractIIns => super::subtract_i_ins::SubtractIIns.execute(lda, constants, ins),
            Self::SubtractIns => super::subtract_ins::SubtractIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::AddIIns => super::add_i_ins::AddIIns.stack_pop_count(ins, abc),
            Self::AddIns => super::add_ins::AddIns.stack_pop_count(ins, abc),
            Self::DecrementIIns => super::decrement_i_ins::DecrementIIns.stack_pop_count(ins, abc),
            Self::DecrementIns => super::decrement_ins::DecrementIns.stack_pop_count(ins, abc),
            Self::DivideIns => super::divide_ins::DivideIns.stack_pop_count(ins, abc),
            Self::IncrementIIns => super::increment_i_ins::IncrementIIns.stack_pop_count(ins, abc),
            Self::IncrementIns => super::increment_ins::IncrementIns.stack_pop_count(ins, abc),
            Self::ModuloIns => super::modulo_ins::ModuloIns.stack_pop_count(ins, abc),
            Self::MultiplyIIns => super::multiply_i_ins::MultiplyIIns.stack_pop_count(ins, abc),
            Self::MultiplyIns => super::multiply_ins::MultiplyIns.stack_pop_count(ins, abc),
            Self::NegateIIns => super::negate_i_ins::NegateIIns.stack_pop_count(ins, abc),
            Self::NegateIns => super::negate_ins::NegateIns.stack_pop_count(ins, abc),
            Self::NotIns => super::not_ins::NotIns.stack_pop_count(ins, abc),
            Self::SubtractIIns => super::subtract_i_ins::SubtractIIns.stack_pop_count(ins, abc),
            Self::SubtractIns => super::subtract_ins::SubtractIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::AddIIns => super::add_i_ins::AddIIns.stack_push_count(ins, abc),
            Self::AddIns => super::add_ins::AddIns.stack_push_count(ins, abc),
            Self::DecrementIIns => super::decrement_i_ins::DecrementIIns.stack_push_count(ins, abc),
            Self::DecrementIns => super::decrement_ins::DecrementIns.stack_push_count(ins, abc),
            Self::DivideIns => super::divide_ins::DivideIns.stack_push_count(ins, abc),
            Self::IncrementIIns => super::increment_i_ins::IncrementIIns.stack_push_count(ins, abc),
            Self::IncrementIns => super::increment_ins::IncrementIns.stack_push_count(ins, abc),
            Self::ModuloIns => super::modulo_ins::ModuloIns.stack_push_count(ins, abc),
            Self::MultiplyIIns => super::multiply_i_ins::MultiplyIIns.stack_push_count(ins, abc),
            Self::MultiplyIns => super::multiply_ins::MultiplyIns.stack_push_count(ins, abc),
            Self::NegateIIns => super::negate_i_ins::NegateIIns.stack_push_count(ins, abc),
            Self::NegateIns => super::negate_ins::NegateIns.stack_push_count(ins, abc),
            Self::NotIns => super::not_ins::NotIns.stack_push_count(ins, abc),
            Self::SubtractIIns => super::subtract_i_ins::SubtractIIns.stack_push_count(ins, abc),
            Self::SubtractIns => super::subtract_ins::SubtractIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::AddIIns => super::add_i_ins::AddIIns.translate(ctx),
            Self::AddIns => super::add_ins::AddIns.translate(ctx),
            Self::DecrementIIns => super::decrement_i_ins::DecrementIIns.translate(ctx),
            Self::DecrementIns => super::decrement_ins::DecrementIns.translate(ctx),
            Self::DivideIns => super::divide_ins::DivideIns.translate(ctx),
            Self::IncrementIIns => super::increment_i_ins::IncrementIIns.translate(ctx),
            Self::IncrementIns => super::increment_ins::IncrementIns.translate(ctx),
            Self::ModuloIns => super::modulo_ins::ModuloIns.translate(ctx),
            Self::MultiplyIIns => super::multiply_i_ins::MultiplyIIns.translate(ctx),
            Self::MultiplyIns => super::multiply_ins::MultiplyIns.translate(ctx),
            Self::NegateIIns => super::negate_i_ins::NegateIIns.translate(ctx),
            Self::NegateIns => super::negate_ins::NegateIns.translate(ctx),
            Self::NotIns => super::not_ins::NotIns.translate(ctx),
            Self::SubtractIIns => super::subtract_i_ins::SubtractIIns.translate(ctx),
            Self::SubtractIns => super::subtract_ins::SubtractIns.translate(ctx),
        }
    }
}
