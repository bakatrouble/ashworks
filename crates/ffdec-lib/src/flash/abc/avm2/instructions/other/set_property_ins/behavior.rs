// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5) for `SetPropertyIns` and
//! `InitPropertyIns`. Bodies stay in their existing modules (this package
//! has helper submodules that share them); the enum delegates by opcode.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;
use abc::structured::Abc;

/// `set_property_ins` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetPropertyBehavior {
    /// `SetPropertyIns` (Java `SetPropertyIns`).
    SetPropertyIns,
    /// `InitPropertyIns` (Java `InitPropertyIns`).
    InitPropertyIns,
}

impl InsBehavior for SetPropertyBehavior {
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.definition(),
            Self::InitPropertyIns => super::init_property_ins::InitPropertyIns.definition(),
        }
    }

    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.translate(ctx),
            Self::InitPropertyIns => super::init_property_ins::InitPropertyIns.translate(ctx),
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
            Self::SetPropertyIns => super::SetPropertyIns.execute(lda, constants, ins),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.execute(lda, constants, ins)
            }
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
            Self::SetPropertyIns => super::SetPropertyIns.verify(lda, constants, ins),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.verify(lda, constants, ins)
            }
        }
    }

    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.stack_pop_count(ins, abc),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.stack_pop_count(ins, abc)
            }
        }
    }

    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.stack_push_count(ins, abc),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.stack_push_count(ins, abc)
            }
        }
    }

    fn is_exit_instruction(&self) -> bool {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.is_exit_instruction(),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.is_exit_instruction()
            }
        }
    }

    fn is_not_compile_time_supported(&self) -> bool {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.is_not_compile_time_supported(),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.is_not_compile_time_supported()
            }
        }
    }

    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn scope_stack_delta(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.scope_stack_delta(ins, abc),
            Self::InitPropertyIns => {
                super::init_property_ins::InitPropertyIns.scope_stack_delta(ins, abc)
            }
        }
    }

    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn target_type(&self, ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        match self {
            Self::SetPropertyIns => super::SetPropertyIns.target_type(ctx),
            Self::InitPropertyIns => super::init_property_ins::InitPropertyIns.target_type(ctx),
        }
    }
}
