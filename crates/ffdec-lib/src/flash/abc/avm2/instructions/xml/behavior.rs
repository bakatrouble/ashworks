// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `xml`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `xml` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlBehavior {
    /// `CheckFilterIns` (Java `CheckFilterIns`).
    CheckFilterIns,
    /// `DxnsIns` (Java `DxnsIns`).
    DxnsIns,
    /// `DxnsLateIns` (Java `DxnsLateIns`).
    DxnsLateIns,
    /// `EscXAttrIns` (Java `EscXAttrIns`).
    EscXAttrIns,
    /// `EscXElemIns` (Java `EscXElemIns`).
    EscXElemIns,
}

impl InsBehavior for XmlBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::CheckFilterIns => super::check_filter_ins::CheckFilterIns.definition(),
            Self::DxnsIns => super::dxns_ins::DxnsIns.definition(),
            Self::DxnsLateIns => super::dxns_late_ins::DxnsLateIns.definition(),
            Self::EscXAttrIns => super::esc_x_attr_ins::EscXAttrIns.definition(),
            Self::EscXElemIns => super::esc_x_elem_ins::EscXElemIns.definition(),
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
            Self::CheckFilterIns => {
                super::check_filter_ins::CheckFilterIns.execute(lda, constants, ins)
            }
            Self::DxnsIns => super::dxns_ins::DxnsIns.execute(lda, constants, ins),
            Self::DxnsLateIns => super::dxns_late_ins::DxnsLateIns.execute(lda, constants, ins),
            Self::EscXAttrIns => super::esc_x_attr_ins::EscXAttrIns.execute(lda, constants, ins),
            Self::EscXElemIns => super::esc_x_elem_ins::EscXElemIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::DxnsIns => self.definition().stack_pop,
            Self::CheckFilterIns => {
                super::check_filter_ins::CheckFilterIns.stack_pop_count(ins, abc)
            }
            Self::DxnsLateIns => super::dxns_late_ins::DxnsLateIns.stack_pop_count(ins, abc),
            Self::EscXAttrIns => super::esc_x_attr_ins::EscXAttrIns.stack_pop_count(ins, abc),
            Self::EscXElemIns => super::esc_x_elem_ins::EscXElemIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::DxnsIns | Self::DxnsLateIns => self.definition().stack_push,
            Self::CheckFilterIns => {
                super::check_filter_ins::CheckFilterIns.stack_push_count(ins, abc)
            }
            Self::EscXAttrIns => super::esc_x_attr_ins::EscXAttrIns.stack_push_count(ins, abc),
            Self::EscXElemIns => super::esc_x_elem_ins::EscXElemIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::CheckFilterIns => super::check_filter_ins::CheckFilterIns.translate(ctx),
            Self::DxnsIns => super::dxns_ins::DxnsIns.translate(ctx),
            Self::DxnsLateIns => super::dxns_late_ins::DxnsLateIns.translate(ctx),
            Self::EscXAttrIns => super::esc_x_attr_ins::EscXAttrIns.translate(ctx),
            Self::EscXElemIns => super::esc_x_elem_ins::EscXElemIns.translate(ctx),
        }
    }
}
