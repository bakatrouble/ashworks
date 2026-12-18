// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `executing`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `executing` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutingBehavior {
    /// `CallIns` (Java `CallIns`).
    CallIns,
    /// `CallMethodIns` (Java `CallMethodIns`).
    CallMethodIns,
    /// `CallPropLexIns` (Java `CallPropLexIns`).
    CallPropLexIns,
    /// `CallPropVoidIns` (Java `CallPropVoidIns`).
    CallPropVoidIns,
    /// `CallPropertyIns` (Java `CallPropertyIns`).
    CallPropertyIns,
    /// `CallStaticIns` (Java `CallStaticIns`).
    CallStaticIns,
    /// `CallSuperIns` (Java `CallSuperIns`).
    CallSuperIns,
    /// `CallSuperVoidIns` (Java `CallSuperVoidIns`).
    CallSuperVoidIns,
}

impl InsBehavior for ExecutingBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::CallIns => super::call_ins::CallIns.definition(),
            Self::CallMethodIns => super::call_method_ins::CallMethodIns.definition(),
            Self::CallPropLexIns => super::call_prop_lex_ins::CallPropLexIns.definition(),
            Self::CallPropVoidIns => super::call_prop_void_ins::CallPropVoidIns.definition(),
            Self::CallPropertyIns => super::call_property_ins::CallPropertyIns.definition(),
            Self::CallStaticIns => super::call_static_ins::CallStaticIns.definition(),
            Self::CallSuperIns => super::call_super_ins::CallSuperIns.definition(),
            Self::CallSuperVoidIns => super::call_super_void_ins::CallSuperVoidIns.definition(),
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
            Self::CallIns => super::call_ins::CallIns.execute(lda, constants, ins),
            Self::CallMethodIns => {
                super::call_method_ins::CallMethodIns.execute(lda, constants, ins)
            }
            Self::CallPropLexIns => {
                super::call_prop_lex_ins::CallPropLexIns.execute(lda, constants, ins)
            }
            Self::CallPropVoidIns => {
                super::call_prop_void_ins::CallPropVoidIns.execute(lda, constants, ins)
            }
            Self::CallPropertyIns => {
                super::call_property_ins::CallPropertyIns.execute(lda, constants, ins)
            }
            Self::CallStaticIns => {
                super::call_static_ins::CallStaticIns.execute(lda, constants, ins)
            }
            Self::CallSuperIns => super::call_super_ins::CallSuperIns.execute(lda, constants, ins),
            Self::CallSuperVoidIns => {
                super::call_super_void_ins::CallSuperVoidIns.execute(lda, constants, ins)
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn is_not_compile_time_supported(&self) -> bool {
        match self {
            Self::CallIns => super::call_ins::CallIns.is_not_compile_time_supported(),
            Self::CallMethodIns => {
                super::call_method_ins::CallMethodIns.is_not_compile_time_supported()
            }
            Self::CallPropLexIns => {
                super::call_prop_lex_ins::CallPropLexIns.is_not_compile_time_supported()
            }
            Self::CallPropVoidIns => {
                super::call_prop_void_ins::CallPropVoidIns.is_not_compile_time_supported()
            }
            Self::CallPropertyIns => {
                super::call_property_ins::CallPropertyIns.is_not_compile_time_supported()
            }
            Self::CallStaticIns => {
                super::call_static_ins::CallStaticIns.is_not_compile_time_supported()
            }
            Self::CallSuperIns => {
                super::call_super_ins::CallSuperIns.is_not_compile_time_supported()
            }
            Self::CallSuperVoidIns => {
                super::call_super_void_ins::CallSuperVoidIns.is_not_compile_time_supported()
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::CallIns => super::call_ins::CallIns.stack_pop_count(ins, abc),
            Self::CallMethodIns => super::call_method_ins::CallMethodIns.stack_pop_count(ins, abc),
            Self::CallPropLexIns => {
                super::call_prop_lex_ins::CallPropLexIns.stack_pop_count(ins, abc)
            }
            Self::CallPropVoidIns => {
                super::call_prop_void_ins::CallPropVoidIns.stack_pop_count(ins, abc)
            }
            Self::CallPropertyIns => {
                super::call_property_ins::CallPropertyIns.stack_pop_count(ins, abc)
            }
            Self::CallStaticIns => super::call_static_ins::CallStaticIns.stack_pop_count(ins, abc),
            Self::CallSuperIns => super::call_super_ins::CallSuperIns.stack_pop_count(ins, abc),
            Self::CallSuperVoidIns => {
                super::call_super_void_ins::CallSuperVoidIns.stack_pop_count(ins, abc)
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::CallPropVoidIns | Self::CallSuperVoidIns => self.definition().stack_push,
            Self::CallIns => super::call_ins::CallIns.stack_push_count(ins, abc),
            Self::CallMethodIns => super::call_method_ins::CallMethodIns.stack_push_count(ins, abc),
            Self::CallPropLexIns => {
                super::call_prop_lex_ins::CallPropLexIns.stack_push_count(ins, abc)
            }
            Self::CallPropertyIns => {
                super::call_property_ins::CallPropertyIns.stack_push_count(ins, abc)
            }
            Self::CallStaticIns => super::call_static_ins::CallStaticIns.stack_push_count(ins, abc),
            Self::CallSuperIns => super::call_super_ins::CallSuperIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::CallIns => super::call_ins::CallIns.translate(ctx),
            Self::CallMethodIns => super::call_method_ins::CallMethodIns.translate(ctx),
            Self::CallPropLexIns => super::call_prop_lex_ins::CallPropLexIns.translate(ctx),
            Self::CallPropVoidIns => super::call_prop_void_ins::CallPropVoidIns.translate(ctx),
            Self::CallPropertyIns => super::call_property_ins::CallPropertyIns.translate(ctx),
            Self::CallStaticIns => super::call_static_ins::CallStaticIns.translate(ctx),
            Self::CallSuperIns => super::call_super_ins::CallSuperIns.translate(ctx),
            Self::CallSuperVoidIns => super::call_super_void_ins::CallSuperVoidIns.translate(ctx),
        }
    }
}
