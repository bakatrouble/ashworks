// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `jumps`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `jumps` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpsBehavior {
    /// `IfEqIns` (Java `IfEqIns`).
    IfEqIns,
    /// `IfFalseIns` (Java `IfFalseIns`).
    IfFalseIns,
    /// `IfGeIns` (Java `IfGeIns`).
    IfGeIns,
    /// `IfGtIns` (Java `IfGtIns`).
    IfGtIns,
    /// `IfLeIns` (Java `IfLeIns`).
    IfLeIns,
    /// `IfLtIns` (Java `IfLtIns`).
    IfLtIns,
    /// `IfNeIns` (Java `IfNeIns`).
    IfNeIns,
    /// `IfNGeIns` (Java `IfNGeIns`).
    IfNGeIns,
    /// `IfNGtIns` (Java `IfNGtIns`).
    IfNGtIns,
    /// `IfNLeIns` (Java `IfNLeIns`).
    IfNLeIns,
    /// `IfNLtIns` (Java `IfNLtIns`).
    IfNLtIns,
    /// `IfStrictEqIns` (Java `IfStrictEqIns`).
    IfStrictEqIns,
    /// `IfStrictNeIns` (Java `IfStrictNeIns`).
    IfStrictNeIns,
    /// `IfTrueIns` (Java `IfTrueIns`).
    IfTrueIns,
    /// `JumpIns` (Java `JumpIns`).
    JumpIns,
    /// `LookupSwitchIns` (Java `LookupSwitchIns`).
    LookupSwitchIns,
}

impl InsBehavior for JumpsBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::IfEqIns => super::if_eq_ins::IfEqIns.definition(),
            Self::IfFalseIns => super::if_false_ins::IfFalseIns.definition(),
            Self::IfGeIns => super::if_ge_ins::IfGeIns.definition(),
            Self::IfGtIns => super::if_gt_ins::IfGtIns.definition(),
            Self::IfLeIns => super::if_le_ins::IfLeIns.definition(),
            Self::IfLtIns => super::if_lt_ins::IfLtIns.definition(),
            Self::IfNeIns => super::if_ne_ins::IfNeIns.definition(),
            Self::IfNGeIns => super::if_nge_ins::IfNGeIns.definition(),
            Self::IfNGtIns => super::if_ngt_ins::IfNGtIns.definition(),
            Self::IfNLeIns => super::if_nle_ins::IfNLeIns.definition(),
            Self::IfNLtIns => super::if_nlt_ins::IfNLtIns.definition(),
            Self::IfStrictEqIns => super::if_strict_eq_ins::IfStrictEqIns.definition(),
            Self::IfStrictNeIns => super::if_strict_ne_ins::IfStrictNeIns.definition(),
            Self::IfTrueIns => super::if_true_ins::IfTrueIns.definition(),
            Self::JumpIns => super::jump_ins::JumpIns.definition(),
            Self::LookupSwitchIns => super::lookup_switch_ins::LookupSwitchIns.definition(),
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
            Self::LookupSwitchIns => Ok(false),
            Self::IfEqIns => super::if_eq_ins::IfEqIns.execute(lda, constants, ins),
            Self::IfFalseIns => super::if_false_ins::IfFalseIns.execute(lda, constants, ins),
            Self::IfGeIns => super::if_ge_ins::IfGeIns.execute(lda, constants, ins),
            Self::IfGtIns => super::if_gt_ins::IfGtIns.execute(lda, constants, ins),
            Self::IfLeIns => super::if_le_ins::IfLeIns.execute(lda, constants, ins),
            Self::IfLtIns => super::if_lt_ins::IfLtIns.execute(lda, constants, ins),
            Self::IfNeIns => super::if_ne_ins::IfNeIns.execute(lda, constants, ins),
            Self::IfNGeIns => super::if_nge_ins::IfNGeIns.execute(lda, constants, ins),
            Self::IfNGtIns => super::if_ngt_ins::IfNGtIns.execute(lda, constants, ins),
            Self::IfNLeIns => super::if_nle_ins::IfNLeIns.execute(lda, constants, ins),
            Self::IfNLtIns => super::if_nlt_ins::IfNLtIns.execute(lda, constants, ins),
            Self::IfStrictEqIns => {
                super::if_strict_eq_ins::IfStrictEqIns.execute(lda, constants, ins)
            }
            Self::IfStrictNeIns => {
                super::if_strict_ne_ins::IfStrictNeIns.execute(lda, constants, ins)
            }
            Self::IfTrueIns => super::if_true_ins::IfTrueIns.execute(lda, constants, ins),
            Self::JumpIns => super::jump_ins::JumpIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::JumpIns => self.definition().stack_pop,
            Self::IfEqIns => super::if_eq_ins::IfEqIns.stack_pop_count(ins, abc),
            Self::IfFalseIns => super::if_false_ins::IfFalseIns.stack_pop_count(ins, abc),
            Self::IfGeIns => super::if_ge_ins::IfGeIns.stack_pop_count(ins, abc),
            Self::IfGtIns => super::if_gt_ins::IfGtIns.stack_pop_count(ins, abc),
            Self::IfLeIns => super::if_le_ins::IfLeIns.stack_pop_count(ins, abc),
            Self::IfLtIns => super::if_lt_ins::IfLtIns.stack_pop_count(ins, abc),
            Self::IfNeIns => super::if_ne_ins::IfNeIns.stack_pop_count(ins, abc),
            Self::IfNGeIns => super::if_nge_ins::IfNGeIns.stack_pop_count(ins, abc),
            Self::IfNGtIns => super::if_ngt_ins::IfNGtIns.stack_pop_count(ins, abc),
            Self::IfNLeIns => super::if_nle_ins::IfNLeIns.stack_pop_count(ins, abc),
            Self::IfNLtIns => super::if_nlt_ins::IfNLtIns.stack_pop_count(ins, abc),
            Self::IfStrictEqIns => super::if_strict_eq_ins::IfStrictEqIns.stack_pop_count(ins, abc),
            Self::IfStrictNeIns => super::if_strict_ne_ins::IfStrictNeIns.stack_pop_count(ins, abc),
            Self::IfTrueIns => super::if_true_ins::IfTrueIns.stack_pop_count(ins, abc),
            Self::LookupSwitchIns => {
                super::lookup_switch_ins::LookupSwitchIns.stack_pop_count(ins, abc)
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::IfTrueIns | Self::JumpIns | Self::LookupSwitchIns => (),
            Self::IfEqIns => super::if_eq_ins::IfEqIns.translate(ctx),
            Self::IfFalseIns => super::if_false_ins::IfFalseIns.translate(ctx),
            Self::IfGeIns => super::if_ge_ins::IfGeIns.translate(ctx),
            Self::IfGtIns => super::if_gt_ins::IfGtIns.translate(ctx),
            Self::IfLeIns => super::if_le_ins::IfLeIns.translate(ctx),
            Self::IfLtIns => super::if_lt_ins::IfLtIns.translate(ctx),
            Self::IfNeIns => super::if_ne_ins::IfNeIns.translate(ctx),
            Self::IfNGeIns => super::if_nge_ins::IfNGeIns.translate(ctx),
            Self::IfNGtIns => super::if_ngt_ins::IfNGtIns.translate(ctx),
            Self::IfNLeIns => super::if_nle_ins::IfNLeIns.translate(ctx),
            Self::IfNLtIns => super::if_nlt_ins::IfNLtIns.translate(ctx),
            Self::IfStrictEqIns => super::if_strict_eq_ins::IfStrictEqIns.translate(ctx),
            Self::IfStrictNeIns => super::if_strict_ne_ins::IfStrictNeIns.translate(ctx),
        }
    }
}

impl super::super::if_type_ins::IfTypeIns for JumpsBehavior {
    fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::IfEqIns => super::if_eq_ins::IfEqIns.translate_inverted(ctx),
            Self::IfFalseIns => super::if_false_ins::IfFalseIns.translate_inverted(ctx),
            Self::IfGeIns => super::if_ge_ins::IfGeIns.translate_inverted(ctx),
            Self::IfGtIns => super::if_gt_ins::IfGtIns.translate_inverted(ctx),
            Self::IfLeIns => super::if_le_ins::IfLeIns.translate_inverted(ctx),
            Self::IfLtIns => super::if_lt_ins::IfLtIns.translate_inverted(ctx),
            Self::IfNeIns => super::if_ne_ins::IfNeIns.translate_inverted(ctx),
            Self::IfNGeIns => super::if_nge_ins::IfNGeIns.translate_inverted(ctx),
            Self::IfNGtIns => super::if_ngt_ins::IfNGtIns.translate_inverted(ctx),
            Self::IfNLeIns => super::if_nle_ins::IfNLeIns.translate_inverted(ctx),
            Self::IfNLtIns => super::if_nlt_ins::IfNLtIns.translate_inverted(ctx),
            Self::IfStrictEqIns => super::if_strict_eq_ins::IfStrictEqIns.translate_inverted(ctx),
            Self::IfStrictNeIns => super::if_strict_ne_ins::IfStrictNeIns.translate_inverted(ctx),
            Self::IfTrueIns => super::if_true_ins::IfTrueIns.translate_inverted(ctx),
            Self::JumpIns => super::jump_ins::JumpIns.translate_inverted(ctx),
            Self::LookupSwitchIns => (),
        }
    }
}
