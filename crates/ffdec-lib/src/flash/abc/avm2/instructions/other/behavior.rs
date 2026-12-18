// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `other`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `other` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherBehavior {
    /// `BkptIns` (Java `BkptIns`).
    BkptIns,
    /// `BkptLineIns` (Java `BkptLineIns`).
    BkptLineIns,
    /// `DeletePropertyIns` (Java `DeletePropertyIns`).
    DeletePropertyIns,
    /// `FindDefIns` (Java `FindDefIns`).
    FindDefIns,
    /// `FindPropertyIns` (Java `FindPropertyIns`).
    FindPropertyIns,
    /// `FindPropertyStrictIns` (Java `FindPropertyStrictIns`).
    FindPropertyStrictIns,
    /// `GetDescendantsIns` (Java `GetDescendantsIns`).
    GetDescendantsIns,
    /// `GetGlobalScopeIns` (Java `GetGlobalScopeIns`).
    GetGlobalScopeIns,
    /// `GetGlobalSlotIns` (Java `GetGlobalSlotIns`).
    GetGlobalSlotIns,
    /// `GetLexIns` (Java `GetLexIns`).
    GetLexIns,
    /// `GetOuterScopeIns` (Java `GetOuterScopeIns`).
    GetOuterScopeIns,
    /// `GetPropertyIns` (Java `GetPropertyIns`).
    GetPropertyIns,
    /// `GetScopeObjectIns` (Java `GetScopeObjectIns`).
    GetScopeObjectIns,
    /// `GetSlotIns` (Java `GetSlotIns`).
    GetSlotIns,
    /// `GetSuperIns` (Java `GetSuperIns`).
    GetSuperIns,
    /// `HasNext2Ins` (Java `HasNext2Ins`).
    HasNext2Ins,
    /// `HasNextIns` (Java `HasNextIns`).
    HasNextIns,
    /// `InIns` (Java `InIns`).
    InIns,
    /// `LabelIns` (Java `LabelIns`).
    LabelIns,
    /// `NextNameIns` (Java `NextNameIns`).
    NextNameIns,
    /// `NextValueIns` (Java `NextValueIns`).
    NextValueIns,
    /// `NopIns` (Java `NopIns`).
    NopIns,
    /// `ReturnValueIns` (Java `ReturnValueIns`).
    ReturnValueIns,
    /// `ReturnVoidIns` (Java `ReturnVoidIns`).
    ReturnVoidIns,
    /// `SetGlobalSlotIns` (Java `SetGlobalSlotIns`).
    SetGlobalSlotIns,
    /// `SetSlotIns` (Java `SetSlotIns`).
    SetSlotIns,
    /// `SetSuperIns` (Java `SetSuperIns`).
    SetSuperIns,
    /// `ThrowIns` (Java `ThrowIns`).
    ThrowIns,
    /// `TimestampIns` (Java `TimestampIns`).
    TimestampIns,
}

impl InsBehavior for OtherBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::BkptIns => super::bkpt_ins::BkptIns.definition(),
            Self::BkptLineIns => super::bkpt_line_ins::BkptLineIns.definition(),
            Self::DeletePropertyIns => super::delete_property_ins::DeletePropertyIns.definition(),
            Self::FindDefIns => super::find_def_ins::FindDefIns.definition(),
            Self::FindPropertyIns => super::find_property_ins::FindPropertyIns.definition(),
            Self::FindPropertyStrictIns => {
                super::find_property_strict_ins::FindPropertyStrictIns.definition()
            }
            Self::GetDescendantsIns => super::get_descendants_ins::GetDescendantsIns.definition(),
            Self::GetGlobalScopeIns => super::get_global_scope_ins::GetGlobalScopeIns.definition(),
            Self::GetGlobalSlotIns => super::get_global_slot_ins::GetGlobalSlotIns.definition(),
            Self::GetLexIns => super::get_lex_ins::GetLexIns.definition(),
            Self::GetOuterScopeIns => super::get_outer_scope_ins::GetOuterScopeIns.definition(),
            Self::GetPropertyIns => super::get_property_ins::GetPropertyIns.definition(),
            Self::GetScopeObjectIns => super::get_scope_object_ins::GetScopeObjectIns.definition(),
            Self::GetSlotIns => super::get_slot_ins::GetSlotIns.definition(),
            Self::GetSuperIns => super::get_super_ins::GetSuperIns.definition(),
            Self::HasNext2Ins => super::has_next2_ins::HasNext2Ins.definition(),
            Self::HasNextIns => super::has_next_ins::HasNextIns.definition(),
            Self::InIns => super::in_ins::InIns.definition(),
            Self::LabelIns => super::label_ins::LabelIns.definition(),
            Self::NextNameIns => super::next_name_ins::NextNameIns.definition(),
            Self::NextValueIns => super::next_value_ins::NextValueIns.definition(),
            Self::NopIns => super::nop_ins::NopIns.definition(),
            Self::ReturnValueIns => super::return_value_ins::ReturnValueIns.definition(),
            Self::ReturnVoidIns => super::return_void_ins::ReturnVoidIns.definition(),
            Self::SetGlobalSlotIns => super::set_global_slot_ins::SetGlobalSlotIns.definition(),
            Self::SetSlotIns => super::set_slot_ins::SetSlotIns.definition(),
            Self::SetSuperIns => super::set_super_ins::SetSuperIns.definition(),
            Self::ThrowIns => super::throw_ins::ThrowIns.definition(),
            Self::TimestampIns => super::timestamp_ins::TimestampIns.definition(),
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
            Self::DeletePropertyIns
            | Self::FindDefIns
            | Self::GetDescendantsIns
            | Self::GetGlobalSlotIns
            | Self::GetLexIns
            | Self::GetOuterScopeIns
            | Self::GetScopeObjectIns
            | Self::GetSlotIns
            | Self::GetSuperIns
            | Self::HasNext2Ins
            | Self::HasNextIns
            | Self::InIns
            | Self::NextNameIns
            | Self::NextValueIns
            | Self::SetGlobalSlotIns
            | Self::SetSlotIns
            | Self::SetSuperIns => Ok(false),
            Self::BkptIns => super::bkpt_ins::BkptIns.execute(lda, constants, ins),
            Self::BkptLineIns => super::bkpt_line_ins::BkptLineIns.execute(lda, constants, ins),
            Self::FindPropertyIns => {
                super::find_property_ins::FindPropertyIns.execute(lda, constants, ins)
            }
            Self::FindPropertyStrictIns => {
                super::find_property_strict_ins::FindPropertyStrictIns.execute(lda, constants, ins)
            }
            Self::GetGlobalScopeIns => {
                super::get_global_scope_ins::GetGlobalScopeIns.execute(lda, constants, ins)
            }
            Self::GetPropertyIns => {
                super::get_property_ins::GetPropertyIns.execute(lda, constants, ins)
            }
            Self::LabelIns => super::label_ins::LabelIns.execute(lda, constants, ins),
            Self::NopIns => super::nop_ins::NopIns.execute(lda, constants, ins),
            Self::ReturnValueIns => {
                super::return_value_ins::ReturnValueIns.execute(lda, constants, ins)
            }
            Self::ReturnVoidIns => {
                super::return_void_ins::ReturnVoidIns.execute(lda, constants, ins)
            }
            Self::ThrowIns => super::throw_ins::ThrowIns.execute(lda, constants, ins),
            Self::TimestampIns => super::timestamp_ins::TimestampIns.execute(lda, constants, ins),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn is_exit_instruction(&self) -> bool {
        match self {
            Self::BkptIns
            | Self::BkptLineIns
            | Self::DeletePropertyIns
            | Self::FindDefIns
            | Self::FindPropertyIns
            | Self::FindPropertyStrictIns
            | Self::GetDescendantsIns
            | Self::GetGlobalScopeIns
            | Self::GetGlobalSlotIns
            | Self::GetLexIns
            | Self::GetOuterScopeIns
            | Self::GetPropertyIns
            | Self::GetScopeObjectIns
            | Self::GetSlotIns
            | Self::GetSuperIns
            | Self::HasNext2Ins
            | Self::HasNextIns
            | Self::InIns
            | Self::LabelIns
            | Self::NextNameIns
            | Self::NextValueIns
            | Self::NopIns
            | Self::SetGlobalSlotIns
            | Self::SetSlotIns
            | Self::SetSuperIns
            | Self::TimestampIns => self.definition().is_exit_instruction,
            Self::ReturnValueIns => super::return_value_ins::ReturnValueIns.is_exit_instruction(),
            Self::ReturnVoidIns => super::return_void_ins::ReturnVoidIns.is_exit_instruction(),
            Self::ThrowIns => super::throw_ins::ThrowIns.is_exit_instruction(),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn is_not_compile_time_supported(&self) -> bool {
        match self {
            Self::BkptIns
            | Self::BkptLineIns
            | Self::DeletePropertyIns
            | Self::FindDefIns
            | Self::GetDescendantsIns
            | Self::GetGlobalScopeIns
            | Self::GetGlobalSlotIns
            | Self::GetLexIns
            | Self::GetOuterScopeIns
            | Self::GetPropertyIns
            | Self::GetScopeObjectIns
            | Self::GetSlotIns
            | Self::GetSuperIns
            | Self::HasNext2Ins
            | Self::HasNextIns
            | Self::InIns
            | Self::LabelIns
            | Self::NextNameIns
            | Self::NextValueIns
            | Self::NopIns
            | Self::ReturnValueIns
            | Self::ReturnVoidIns
            | Self::SetGlobalSlotIns
            | Self::SetSlotIns
            | Self::SetSuperIns
            | Self::ThrowIns
            | Self::TimestampIns => false,
            Self::FindPropertyIns => {
                super::find_property_ins::FindPropertyIns.is_not_compile_time_supported()
            }
            Self::FindPropertyStrictIns => super::find_property_strict_ins::FindPropertyStrictIns
                .is_not_compile_time_supported(),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn scope_stack_delta(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::BkptIns
            | Self::BkptLineIns
            | Self::DeletePropertyIns
            | Self::FindPropertyIns
            | Self::FindPropertyStrictIns
            | Self::GetDescendantsIns
            | Self::GetGlobalScopeIns
            | Self::GetGlobalSlotIns
            | Self::GetLexIns
            | Self::GetOuterScopeIns
            | Self::GetPropertyIns
            | Self::GetScopeObjectIns
            | Self::GetSlotIns
            | Self::GetSuperIns
            | Self::HasNext2Ins
            | Self::HasNextIns
            | Self::InIns
            | Self::LabelIns
            | Self::NextNameIns
            | Self::NextValueIns
            | Self::NopIns
            | Self::ReturnValueIns
            | Self::ReturnVoidIns
            | Self::SetGlobalSlotIns
            | Self::SetSlotIns
            | Self::SetSuperIns
            | Self::ThrowIns
            | Self::TimestampIns => 0,
            Self::FindDefIns => super::find_def_ins::FindDefIns.scope_stack_delta(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::BkptIns
            | Self::BkptLineIns
            | Self::FindDefIns
            | Self::GetGlobalScopeIns
            | Self::GetGlobalSlotIns
            | Self::GetLexIns
            | Self::GetScopeObjectIns
            | Self::HasNext2Ins
            | Self::LabelIns
            | Self::NopIns
            | Self::ReturnVoidIns
            | Self::TimestampIns => self.definition().stack_pop,
            Self::DeletePropertyIns => {
                super::delete_property_ins::DeletePropertyIns.stack_pop_count(ins, abc)
            }
            Self::FindPropertyIns => {
                super::find_property_ins::FindPropertyIns.stack_pop_count(ins, abc)
            }
            Self::FindPropertyStrictIns => {
                super::find_property_strict_ins::FindPropertyStrictIns.stack_pop_count(ins, abc)
            }
            Self::GetDescendantsIns => {
                super::get_descendants_ins::GetDescendantsIns.stack_pop_count(ins, abc)
            }
            Self::GetOuterScopeIns => {
                super::get_outer_scope_ins::GetOuterScopeIns.stack_pop_count(ins, abc)
            }
            Self::GetPropertyIns => {
                super::get_property_ins::GetPropertyIns.stack_pop_count(ins, abc)
            }
            Self::GetSlotIns => super::get_slot_ins::GetSlotIns.stack_pop_count(ins, abc),
            Self::GetSuperIns => super::get_super_ins::GetSuperIns.stack_pop_count(ins, abc),
            Self::HasNextIns => super::has_next_ins::HasNextIns.stack_pop_count(ins, abc),
            Self::InIns => super::in_ins::InIns.stack_pop_count(ins, abc),
            Self::NextNameIns => super::next_name_ins::NextNameIns.stack_pop_count(ins, abc),
            Self::NextValueIns => super::next_value_ins::NextValueIns.stack_pop_count(ins, abc),
            Self::ReturnValueIns => {
                super::return_value_ins::ReturnValueIns.stack_pop_count(ins, abc)
            }
            Self::SetGlobalSlotIns => {
                super::set_global_slot_ins::SetGlobalSlotIns.stack_pop_count(ins, abc)
            }
            Self::SetSlotIns => super::set_slot_ins::SetSlotIns.stack_pop_count(ins, abc),
            Self::SetSuperIns => super::set_super_ins::SetSuperIns.stack_pop_count(ins, abc),
            Self::ThrowIns => super::throw_ins::ThrowIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::BkptIns
            | Self::BkptLineIns
            | Self::FindDefIns
            | Self::LabelIns
            | Self::NopIns
            | Self::ReturnValueIns
            | Self::ReturnVoidIns
            | Self::SetGlobalSlotIns
            | Self::SetSlotIns
            | Self::SetSuperIns
            | Self::ThrowIns
            | Self::TimestampIns => self.definition().stack_push,
            Self::DeletePropertyIns => {
                super::delete_property_ins::DeletePropertyIns.stack_push_count(ins, abc)
            }
            Self::FindPropertyIns => {
                super::find_property_ins::FindPropertyIns.stack_push_count(ins, abc)
            }
            Self::FindPropertyStrictIns => {
                super::find_property_strict_ins::FindPropertyStrictIns.stack_push_count(ins, abc)
            }
            Self::GetDescendantsIns => {
                super::get_descendants_ins::GetDescendantsIns.stack_push_count(ins, abc)
            }
            Self::GetGlobalScopeIns => {
                super::get_global_scope_ins::GetGlobalScopeIns.stack_push_count(ins, abc)
            }
            Self::GetGlobalSlotIns => {
                super::get_global_slot_ins::GetGlobalSlotIns.stack_push_count(ins, abc)
            }
            Self::GetLexIns => super::get_lex_ins::GetLexIns.stack_push_count(ins, abc),
            Self::GetOuterScopeIns => {
                super::get_outer_scope_ins::GetOuterScopeIns.stack_push_count(ins, abc)
            }
            Self::GetPropertyIns => {
                super::get_property_ins::GetPropertyIns.stack_push_count(ins, abc)
            }
            Self::GetScopeObjectIns => {
                super::get_scope_object_ins::GetScopeObjectIns.stack_push_count(ins, abc)
            }
            Self::GetSlotIns => super::get_slot_ins::GetSlotIns.stack_push_count(ins, abc),
            Self::GetSuperIns => super::get_super_ins::GetSuperIns.stack_push_count(ins, abc),
            Self::HasNext2Ins => super::has_next2_ins::HasNext2Ins.stack_push_count(ins, abc),
            Self::HasNextIns => super::has_next_ins::HasNextIns.stack_push_count(ins, abc),
            Self::InIns => super::in_ins::InIns.stack_push_count(ins, abc),
            Self::NextNameIns => super::next_name_ins::NextNameIns.stack_push_count(ins, abc),
            Self::NextValueIns => super::next_value_ins::NextValueIns.stack_push_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::BkptIns
            | Self::BkptLineIns
            | Self::LabelIns
            | Self::NopIns
            | Self::TimestampIns => (),
            Self::DeletePropertyIns => super::delete_property_ins::DeletePropertyIns.translate(ctx),
            Self::FindDefIns => super::find_def_ins::FindDefIns.translate(ctx),
            Self::FindPropertyIns => super::find_property_ins::FindPropertyIns.translate(ctx),
            Self::FindPropertyStrictIns => {
                super::find_property_strict_ins::FindPropertyStrictIns.translate(ctx);
            }
            Self::GetDescendantsIns => super::get_descendants_ins::GetDescendantsIns.translate(ctx),
            Self::GetGlobalScopeIns => {
                super::get_global_scope_ins::GetGlobalScopeIns.translate(ctx);
            }
            Self::GetGlobalSlotIns => super::get_global_slot_ins::GetGlobalSlotIns.translate(ctx),
            Self::GetLexIns => super::get_lex_ins::GetLexIns.translate(ctx),
            Self::GetOuterScopeIns => super::get_outer_scope_ins::GetOuterScopeIns.translate(ctx),
            Self::GetPropertyIns => super::get_property_ins::GetPropertyIns.translate(ctx),
            Self::GetScopeObjectIns => {
                super::get_scope_object_ins::GetScopeObjectIns.translate(ctx);
            }
            Self::GetSlotIns => super::get_slot_ins::GetSlotIns.translate(ctx),
            Self::GetSuperIns => super::get_super_ins::GetSuperIns.translate(ctx),
            Self::HasNext2Ins => super::has_next2_ins::HasNext2Ins.translate(ctx),
            Self::HasNextIns => super::has_next_ins::HasNextIns.translate(ctx),
            Self::InIns => super::in_ins::InIns.translate(ctx),
            Self::NextNameIns => super::next_name_ins::NextNameIns.translate(ctx),
            Self::NextValueIns => super::next_value_ins::NextValueIns.translate(ctx),
            Self::ReturnValueIns => super::return_value_ins::ReturnValueIns.translate(ctx),
            Self::ReturnVoidIns => super::return_void_ins::ReturnVoidIns.translate(ctx),
            Self::SetGlobalSlotIns => super::set_global_slot_ins::SetGlobalSlotIns.translate(ctx),
            Self::SetSlotIns => super::set_slot_ins::SetSlotIns.translate(ctx),
            Self::SetSuperIns => super::set_super_ins::SetSuperIns.translate(ctx),
            Self::ThrowIns => super::throw_ins::ThrowIns.translate(ctx),
        }
    }
}
