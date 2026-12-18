// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `stack`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `stack` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackBehavior {
    /// `DupIns` (Java `DupIns`).
    DupIns,
    /// `PopIns` (Java `PopIns`).
    PopIns,
    /// `PopScopeIns` (Java `PopScopeIns`).
    PopScopeIns,
    /// `PushByteIns` (Java `PushByteIns`).
    PushByteIns,
    /// `PushDoubleIns` (Java `PushDoubleIns`).
    PushDoubleIns,
    /// `PushFalseIns` (Java `PushFalseIns`).
    PushFalseIns,
    /// `PushIntIns` (Java `PushIntIns`).
    PushIntIns,
    /// `PushNamespaceIns` (Java `PushNamespaceIns`).
    PushNamespaceIns,
    /// `PushNanIns` (Java `PushNanIns`).
    PushNanIns,
    /// `PushNullIns` (Java `PushNullIns`).
    PushNullIns,
    /// `PushScopeIns` (Java `PushScopeIns`).
    PushScopeIns,
    /// `PushShortIns` (Java `PushShortIns`).
    PushShortIns,
    /// `PushStringIns` (Java `PushStringIns`).
    PushStringIns,
    /// `PushTrueIns` (Java `PushTrueIns`).
    PushTrueIns,
    /// `PushUIntIns` (Java `PushUIntIns`).
    PushUIntIns,
    /// `PushUndefinedIns` (Java `PushUndefinedIns`).
    PushUndefinedIns,
    /// `PushWithIns` (Java `PushWithIns`).
    PushWithIns,
    /// `SwapIns` (Java `SwapIns`).
    SwapIns,
}

impl InsBehavior for StackBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::DupIns => super::dup_ins::DupIns.definition(),
            Self::PopIns => super::pop_ins::PopIns.definition(),
            Self::PopScopeIns => super::pop_scope_ins::PopScopeIns.definition(),
            Self::PushByteIns => super::push_byte_ins::PushByteIns.definition(),
            Self::PushDoubleIns => super::push_double_ins::PushDoubleIns.definition(),
            Self::PushFalseIns => super::push_false_ins::PushFalseIns.definition(),
            Self::PushIntIns => super::push_int_ins::PushIntIns.definition(),
            Self::PushNamespaceIns => super::push_namespace_ins::PushNamespaceIns.definition(),
            Self::PushNanIns => super::push_nan_ins::PushNanIns.definition(),
            Self::PushNullIns => super::push_null_ins::PushNullIns.definition(),
            Self::PushScopeIns => super::push_scope_ins::PushScopeIns.definition(),
            Self::PushShortIns => super::push_short_ins::PushShortIns.definition(),
            Self::PushStringIns => super::push_string_ins::PushStringIns.definition(),
            Self::PushTrueIns => super::push_true_ins::PushTrueIns.definition(),
            Self::PushUIntIns => super::push_uint_ins::PushUIntIns.definition(),
            Self::PushUndefinedIns => super::push_undefined_ins::PushUndefinedIns.definition(),
            Self::PushWithIns => super::push_with_ins::PushWithIns.definition(),
            Self::SwapIns => super::swap_ins::SwapIns.definition(),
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
            Self::PushNamespaceIns | Self::PushWithIns => Ok(false),
            Self::DupIns => super::dup_ins::DupIns.execute(lda, constants, ins),
            Self::PopIns => super::pop_ins::PopIns.execute(lda, constants, ins),
            Self::PopScopeIns => super::pop_scope_ins::PopScopeIns.execute(lda, constants, ins),
            Self::PushByteIns => super::push_byte_ins::PushByteIns.execute(lda, constants, ins),
            Self::PushDoubleIns => {
                super::push_double_ins::PushDoubleIns.execute(lda, constants, ins)
            }
            Self::PushFalseIns => super::push_false_ins::PushFalseIns.execute(lda, constants, ins),
            Self::PushIntIns => super::push_int_ins::PushIntIns.execute(lda, constants, ins),
            Self::PushNanIns => super::push_nan_ins::PushNanIns.execute(lda, constants, ins),
            Self::PushNullIns => super::push_null_ins::PushNullIns.execute(lda, constants, ins),
            Self::PushScopeIns => super::push_scope_ins::PushScopeIns.execute(lda, constants, ins),
            Self::PushShortIns => super::push_short_ins::PushShortIns.execute(lda, constants, ins),
            Self::PushStringIns => {
                super::push_string_ins::PushStringIns.execute(lda, constants, ins)
            }
            Self::PushTrueIns => super::push_true_ins::PushTrueIns.execute(lda, constants, ins),
            Self::PushUIntIns => super::push_uint_ins::PushUIntIns.execute(lda, constants, ins),
            Self::PushUndefinedIns => {
                super::push_undefined_ins::PushUndefinedIns.execute(lda, constants, ins)
            }
            Self::SwapIns => super::swap_ins::SwapIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn is_not_compile_time_supported(&self) -> bool {
        match self {
            Self::DupIns
            | Self::PopIns
            | Self::PopScopeIns
            | Self::PushByteIns
            | Self::PushDoubleIns
            | Self::PushFalseIns
            | Self::PushIntIns
            | Self::PushNamespaceIns
            | Self::PushNanIns
            | Self::PushNullIns
            | Self::PushShortIns
            | Self::PushStringIns
            | Self::PushTrueIns
            | Self::PushUIntIns
            | Self::PushUndefinedIns
            | Self::PushWithIns
            | Self::SwapIns => false,
            Self::PushScopeIns => {
                super::push_scope_ins::PushScopeIns.is_not_compile_time_supported()
            }
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn scope_stack_delta(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::DupIns
            | Self::PopIns
            | Self::PushByteIns
            | Self::PushDoubleIns
            | Self::PushFalseIns
            | Self::PushIntIns
            | Self::PushNamespaceIns
            | Self::PushNanIns
            | Self::PushNullIns
            | Self::PushShortIns
            | Self::PushStringIns
            | Self::PushTrueIns
            | Self::PushUIntIns
            | Self::PushUndefinedIns
            | Self::SwapIns => 0,
            Self::PopScopeIns => super::pop_scope_ins::PopScopeIns.scope_stack_delta(ins, abc),
            Self::PushScopeIns => super::push_scope_ins::PushScopeIns.scope_stack_delta(ins, abc),
            Self::PushWithIns => super::push_with_ins::PushWithIns.scope_stack_delta(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::DupIns => super::dup_ins::DupIns.stack_pop_count(ins, abc),
            Self::PopIns => super::pop_ins::PopIns.stack_pop_count(ins, abc),
            Self::PopScopeIns => super::pop_scope_ins::PopScopeIns.stack_pop_count(ins, abc),
            Self::PushByteIns => super::push_byte_ins::PushByteIns.stack_pop_count(ins, abc),
            Self::PushDoubleIns => super::push_double_ins::PushDoubleIns.stack_pop_count(ins, abc),
            Self::PushFalseIns => super::push_false_ins::PushFalseIns.stack_pop_count(ins, abc),
            Self::PushIntIns => super::push_int_ins::PushIntIns.stack_pop_count(ins, abc),
            Self::PushNamespaceIns => {
                super::push_namespace_ins::PushNamespaceIns.stack_pop_count(ins, abc)
            }
            Self::PushNanIns => super::push_nan_ins::PushNanIns.stack_pop_count(ins, abc),
            Self::PushNullIns => super::push_null_ins::PushNullIns.stack_pop_count(ins, abc),
            Self::PushScopeIns => super::push_scope_ins::PushScopeIns.stack_pop_count(ins, abc),
            Self::PushShortIns => super::push_short_ins::PushShortIns.stack_pop_count(ins, abc),
            Self::PushStringIns => super::push_string_ins::PushStringIns.stack_pop_count(ins, abc),
            Self::PushTrueIns => super::push_true_ins::PushTrueIns.stack_pop_count(ins, abc),
            Self::PushUIntIns => super::push_uint_ins::PushUIntIns.stack_pop_count(ins, abc),
            Self::PushUndefinedIns => {
                super::push_undefined_ins::PushUndefinedIns.stack_pop_count(ins, abc)
            }
            Self::PushWithIns => super::push_with_ins::PushWithIns.stack_pop_count(ins, abc),
            Self::SwapIns => super::swap_ins::SwapIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::DupIns => super::dup_ins::DupIns.stack_push_count(ins, abc),
            Self::PopIns => super::pop_ins::PopIns.stack_push_count(ins, abc),
            Self::PopScopeIns => super::pop_scope_ins::PopScopeIns.stack_push_count(ins, abc),
            Self::PushByteIns => super::push_byte_ins::PushByteIns.stack_push_count(ins, abc),
            Self::PushDoubleIns => super::push_double_ins::PushDoubleIns.stack_push_count(ins, abc),
            Self::PushFalseIns => super::push_false_ins::PushFalseIns.stack_push_count(ins, abc),
            Self::PushIntIns => super::push_int_ins::PushIntIns.stack_push_count(ins, abc),
            Self::PushNamespaceIns => {
                super::push_namespace_ins::PushNamespaceIns.stack_push_count(ins, abc)
            }
            Self::PushNanIns => super::push_nan_ins::PushNanIns.stack_push_count(ins, abc),
            Self::PushNullIns => super::push_null_ins::PushNullIns.stack_push_count(ins, abc),
            Self::PushScopeIns => super::push_scope_ins::PushScopeIns.stack_push_count(ins, abc),
            Self::PushShortIns => super::push_short_ins::PushShortIns.stack_push_count(ins, abc),
            Self::PushStringIns => super::push_string_ins::PushStringIns.stack_push_count(ins, abc),
            Self::PushTrueIns => super::push_true_ins::PushTrueIns.stack_push_count(ins, abc),
            Self::PushUIntIns => super::push_uint_ins::PushUIntIns.stack_push_count(ins, abc),
            Self::PushUndefinedIns => {
                super::push_undefined_ins::PushUndefinedIns.stack_push_count(ins, abc)
            }
            Self::PushWithIns => super::push_with_ins::PushWithIns.stack_push_count(ins, abc),
            Self::SwapIns => super::swap_ins::SwapIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::DupIns => super::dup_ins::DupIns.translate(ctx),
            Self::PopIns => super::pop_ins::PopIns.translate(ctx),
            Self::PopScopeIns => super::pop_scope_ins::PopScopeIns.translate(ctx),
            Self::PushByteIns => super::push_byte_ins::PushByteIns.translate(ctx),
            Self::PushDoubleIns => super::push_double_ins::PushDoubleIns.translate(ctx),
            Self::PushFalseIns => super::push_false_ins::PushFalseIns.translate(ctx),
            Self::PushIntIns => super::push_int_ins::PushIntIns.translate(ctx),
            Self::PushNamespaceIns => super::push_namespace_ins::PushNamespaceIns.translate(ctx),
            Self::PushNanIns => super::push_nan_ins::PushNanIns.translate(ctx),
            Self::PushNullIns => super::push_null_ins::PushNullIns.translate(ctx),
            Self::PushScopeIns => super::push_scope_ins::PushScopeIns.translate(ctx),
            Self::PushShortIns => super::push_short_ins::PushShortIns.translate(ctx),
            Self::PushStringIns => super::push_string_ins::PushStringIns.translate(ctx),
            Self::PushTrueIns => super::push_true_ins::PushTrueIns.translate(ctx),
            Self::PushUIntIns => super::push_uint_ins::PushUIntIns.translate(ctx),
            Self::PushUndefinedIns => super::push_undefined_ins::PushUndefinedIns.translate(ctx),
            Self::PushWithIns => super::push_with_ins::PushWithIns.translate(ctx),
            Self::SwapIns => super::swap_ins::SwapIns.translate(ctx),
        }
    }
}

impl super::super::stack::push_integer_type_ins::PushIntegerTypeIns for StackBehavior {}
