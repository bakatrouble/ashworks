// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `construction`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `construction` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructionBehavior {
    /// `ConstructIns` (Java `ConstructIns`).
    ConstructIns,
    /// `ConstructPropIns` (Java `ConstructPropIns`).
    ConstructPropIns,
    /// `ConstructSuperIns` (Java `ConstructSuperIns`).
    ConstructSuperIns,
    /// `NewActivationIns` (Java `NewActivationIns`).
    NewActivationIns,
    /// `NewArrayIns` (Java `NewArrayIns`).
    NewArrayIns,
    /// `NewCatchIns` (Java `NewCatchIns`).
    NewCatchIns,
    /// `NewClassIns` (Java `NewClassIns`).
    NewClassIns,
    /// `NewFunctionIns` (Java `NewFunctionIns`).
    NewFunctionIns,
    /// `NewObjectIns` (Java `NewObjectIns`).
    NewObjectIns,
}

impl InsBehavior for ConstructionBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::ConstructIns => super::construct_ins::ConstructIns.definition(),
            Self::ConstructPropIns => super::construct_prop_ins::ConstructPropIns.definition(),
            Self::ConstructSuperIns => super::construct_super_ins::ConstructSuperIns.definition(),
            Self::NewActivationIns => super::new_activation_ins::NewActivationIns.definition(),
            Self::NewArrayIns => super::new_array_ins::NewArrayIns.definition(),
            Self::NewCatchIns => super::new_catch_ins::NewCatchIns.definition(),
            Self::NewClassIns => super::new_class_ins::NewClassIns.definition(),
            Self::NewFunctionIns => super::new_function_ins::NewFunctionIns.definition(),
            Self::NewObjectIns => super::new_object_ins::NewObjectIns.definition(),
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
            Self::ConstructPropIns
            | Self::NewActivationIns
            | Self::NewCatchIns
            | Self::NewClassIns
            | Self::NewFunctionIns => Ok(false),
            Self::ConstructIns => super::construct_ins::ConstructIns.execute(lda, constants, ins),
            Self::ConstructSuperIns => {
                super::construct_super_ins::ConstructSuperIns.execute(lda, constants, ins)
            }
            Self::NewArrayIns => super::new_array_ins::NewArrayIns.execute(lda, constants, ins),
            Self::NewObjectIns => super::new_object_ins::NewObjectIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn is_not_compile_time_supported(&self) -> bool {
        match self {
            Self::ConstructPropIns
            | Self::NewActivationIns
            | Self::NewArrayIns
            | Self::NewCatchIns
            | Self::NewClassIns
            | Self::NewFunctionIns
            | Self::NewObjectIns => false,
            Self::ConstructIns => {
                super::construct_ins::ConstructIns.is_not_compile_time_supported()
            }
            Self::ConstructSuperIns => {
                super::construct_super_ins::ConstructSuperIns.is_not_compile_time_supported()
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::NewActivationIns | Self::NewCatchIns | Self::NewFunctionIns => {
                self.definition().stack_pop
            }
            Self::ConstructIns => super::construct_ins::ConstructIns.stack_pop_count(ins, abc),
            Self::ConstructPropIns => {
                super::construct_prop_ins::ConstructPropIns.stack_pop_count(ins, abc)
            }
            Self::ConstructSuperIns => {
                super::construct_super_ins::ConstructSuperIns.stack_pop_count(ins, abc)
            }
            Self::NewArrayIns => super::new_array_ins::NewArrayIns.stack_pop_count(ins, abc),
            Self::NewClassIns => super::new_class_ins::NewClassIns.stack_pop_count(ins, abc),
            Self::NewObjectIns => super::new_object_ins::NewObjectIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::ConstructSuperIns => self.definition().stack_push,
            Self::ConstructIns => super::construct_ins::ConstructIns.stack_push_count(ins, abc),
            Self::ConstructPropIns => {
                super::construct_prop_ins::ConstructPropIns.stack_push_count(ins, abc)
            }
            Self::NewActivationIns => {
                super::new_activation_ins::NewActivationIns.stack_push_count(ins, abc)
            }
            Self::NewArrayIns => super::new_array_ins::NewArrayIns.stack_push_count(ins, abc),
            Self::NewCatchIns => super::new_catch_ins::NewCatchIns.stack_push_count(ins, abc),
            Self::NewClassIns => super::new_class_ins::NewClassIns.stack_push_count(ins, abc),
            Self::NewFunctionIns => {
                super::new_function_ins::NewFunctionIns.stack_push_count(ins, abc)
            }
            Self::NewObjectIns => super::new_object_ins::NewObjectIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::ConstructIns => super::construct_ins::ConstructIns.translate(ctx),
            Self::ConstructPropIns => super::construct_prop_ins::ConstructPropIns.translate(ctx),
            Self::ConstructSuperIns => super::construct_super_ins::ConstructSuperIns.translate(ctx),
            Self::NewActivationIns => super::new_activation_ins::NewActivationIns.translate(ctx),
            Self::NewArrayIns => super::new_array_ins::NewArrayIns.translate(ctx),
            Self::NewCatchIns => super::new_catch_ins::NewCatchIns.translate(ctx),
            Self::NewClassIns => super::new_class_ins::NewClassIns.translate(ctx),
            Self::NewFunctionIns => super::new_function_ins::NewFunctionIns.translate(ctx),
            Self::NewObjectIns => super::new_object_ins::NewObjectIns.translate(ctx),
        }
    }
}
