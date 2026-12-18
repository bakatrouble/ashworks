// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `comparison`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `comparison` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonBehavior {
    /// `EqualsIns` (Java `EqualsIns`).
    EqualsIns,
    /// `GreaterEqualsIns` (Java `GreaterEqualsIns`).
    GreaterEqualsIns,
    /// `GreaterThanIns` (Java `GreaterThanIns`).
    GreaterThanIns,
    /// `LessEqualsIns` (Java `LessEqualsIns`).
    LessEqualsIns,
    /// `LessThanIns` (Java `LessThanIns`).
    LessThanIns,
    /// `StrictEqualsIns` (Java `StrictEqualsIns`).
    StrictEqualsIns,
}

impl InsBehavior for ComparisonBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::EqualsIns => super::equals_ins::EqualsIns.definition(),
            Self::GreaterEqualsIns => super::greater_equals_ins::GreaterEqualsIns.definition(),
            Self::GreaterThanIns => super::greater_than_ins::GreaterThanIns.definition(),
            Self::LessEqualsIns => super::less_equals_ins::LessEqualsIns.definition(),
            Self::LessThanIns => super::less_than_ins::LessThanIns.definition(),
            Self::StrictEqualsIns => super::strict_equals_ins::StrictEqualsIns.definition(),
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
            Self::EqualsIns => super::equals_ins::EqualsIns.execute(lda, constants, ins),
            Self::GreaterEqualsIns => {
                super::greater_equals_ins::GreaterEqualsIns.execute(lda, constants, ins)
            }
            Self::GreaterThanIns => {
                super::greater_than_ins::GreaterThanIns.execute(lda, constants, ins)
            }
            Self::LessEqualsIns => {
                super::less_equals_ins::LessEqualsIns.execute(lda, constants, ins)
            }
            Self::LessThanIns => super::less_than_ins::LessThanIns.execute(lda, constants, ins),
            Self::StrictEqualsIns => {
                super::strict_equals_ins::StrictEqualsIns.execute(lda, constants, ins)
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::EqualsIns => super::equals_ins::EqualsIns.stack_pop_count(ins, abc),
            Self::GreaterEqualsIns => {
                super::greater_equals_ins::GreaterEqualsIns.stack_pop_count(ins, abc)
            }
            Self::GreaterThanIns => {
                super::greater_than_ins::GreaterThanIns.stack_pop_count(ins, abc)
            }
            Self::LessEqualsIns => super::less_equals_ins::LessEqualsIns.stack_pop_count(ins, abc),
            Self::LessThanIns => super::less_than_ins::LessThanIns.stack_pop_count(ins, abc),
            Self::StrictEqualsIns => {
                super::strict_equals_ins::StrictEqualsIns.stack_pop_count(ins, abc)
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::EqualsIns => super::equals_ins::EqualsIns.stack_push_count(ins, abc),
            Self::GreaterEqualsIns => {
                super::greater_equals_ins::GreaterEqualsIns.stack_push_count(ins, abc)
            }
            Self::GreaterThanIns => {
                super::greater_than_ins::GreaterThanIns.stack_push_count(ins, abc)
            }
            Self::LessEqualsIns => super::less_equals_ins::LessEqualsIns.stack_push_count(ins, abc),
            Self::LessThanIns => super::less_than_ins::LessThanIns.stack_push_count(ins, abc),
            Self::StrictEqualsIns => {
                super::strict_equals_ins::StrictEqualsIns.stack_push_count(ins, abc)
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::EqualsIns => super::equals_ins::EqualsIns.translate(ctx),
            Self::GreaterEqualsIns => super::greater_equals_ins::GreaterEqualsIns.translate(ctx),
            Self::GreaterThanIns => super::greater_than_ins::GreaterThanIns.translate(ctx),
            Self::LessEqualsIns => super::less_equals_ins::LessEqualsIns.translate(ctx),
            Self::LessThanIns => super::less_than_ins::LessThanIns.translate(ctx),
            Self::StrictEqualsIns => super::strict_equals_ins::StrictEqualsIns.translate(ctx),
        }
    }
}
