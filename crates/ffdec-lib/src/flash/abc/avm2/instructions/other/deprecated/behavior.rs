// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `other/deprecated`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;
use abc::structured::Abc;

/// `other/deprecated` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeprecatedBehavior {
    /// `CoerceBIns` (Java `CoerceBIns`).
    CoerceBIns,
    /// `CoerceDIns` (Java `CoerceDIns`).
    CoerceDIns,
    /// `CoerceIIns` (Java `CoerceIIns`).
    CoerceIIns,
    /// `CoerceUIns` (Java `CoerceUIns`).
    CoerceUIns,
}

impl InsBehavior for DeprecatedBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::CoerceBIns => super::coerce_b_ins::CoerceBIns.definition(),
            Self::CoerceDIns => super::coerce_d_ins::CoerceDIns.definition(),
            Self::CoerceIIns => super::coerce_i_ins::CoerceIIns.definition(),
            Self::CoerceUIns => super::coerce_u_ins::CoerceUIns.definition(),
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
            Self::CoerceBIns => super::coerce_b_ins::CoerceBIns.execute(lda, constants, ins),
            Self::CoerceDIns => super::coerce_d_ins::CoerceDIns.execute(lda, constants, ins),
            Self::CoerceIIns => super::coerce_i_ins::CoerceIIns.execute(lda, constants, ins),
            Self::CoerceUIns => super::coerce_u_ins::CoerceUIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::CoerceBIns => super::coerce_b_ins::CoerceBIns.stack_pop_count(ins, abc),
            Self::CoerceDIns => super::coerce_d_ins::CoerceDIns.stack_pop_count(ins, abc),
            Self::CoerceIIns => super::coerce_i_ins::CoerceIIns.stack_pop_count(ins, abc),
            Self::CoerceUIns => super::coerce_u_ins::CoerceUIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::CoerceBIns => super::coerce_b_ins::CoerceBIns.stack_push_count(ins, abc),
            Self::CoerceDIns => super::coerce_d_ins::CoerceDIns.stack_push_count(ins, abc),
            Self::CoerceIIns => super::coerce_i_ins::CoerceIIns.stack_push_count(ins, abc),
            Self::CoerceUIns => super::coerce_u_ins::CoerceUIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn target_type(&self, ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        match self {
            Self::CoerceBIns => super::coerce_b_ins::CoerceBIns.target_type(ctx),
            Self::CoerceDIns => super::coerce_d_ins::CoerceDIns.target_type(ctx),
            Self::CoerceIIns => super::coerce_i_ins::CoerceIIns.target_type(ctx),
            Self::CoerceUIns => super::coerce_u_ins::CoerceUIns.target_type(ctx),
        }
    }
}

impl
    crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns
    for DeprecatedBehavior
{
}
