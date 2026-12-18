// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `other/unknown`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::default_verify;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `other/unknown` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownBehavior {
    /// `AbsJumpIns` (Java `AbsJumpIns`).
    AbsJumpIns,
    /// `AddDIns` (Java `AddDIns`).
    AddDIns,
    /// `AllocIns` (Java `AllocIns`).
    AllocIns,
    /// `CallInterfaceIns` (Java `CallInterfaceIns`).
    CallInterfaceIns,
    /// `CallSuperIdIns` (Java `CallSuperIdIns`).
    CallSuperIdIns,
    /// `CodeGenOpIns` (Java `CodeGenOpIns`).
    CodeGenOpIns,
    /// `ConcatIns` (Java `ConcatIns`).
    ConcatIns,
    /// `DecodeIns` (Java `DecodeIns`).
    DecodeIns,
    /// `DelDescendantsIns` (Java `DelDescendantsIns`).
    DelDescendantsIns,
    /// `DeletePropertyLateIns` (Java `DeletePropertyLateIns`).
    DeletePropertyLateIns,
    /// `DoubleToAtomIns` (Java `DoubleToAtomIns`).
    DoubleToAtomIns,
    /// `FindPropGlobalIns` (Java `FindPropGlobalIns`).
    FindPropGlobalIns,
    /// `FindPropGlobalStrictIns` (Java `FindPropGlobalStrictIns`).
    FindPropGlobalStrictIns,
    /// `GetPropertyLateIns` (Java `GetPropertyLateIns`).
    GetPropertyLateIns,
    /// `InvalidIns` (Java `InvalidIns`).
    InvalidIns,
    /// `MarkIns` (Java `MarkIns`).
    MarkIns,
    /// `PrologueIns` (Java `PrologueIns`).
    PrologueIns,
    /// `PushConstantIns` (Java `PushConstantIns`).
    PushConstantIns,
    /// `SendEnterIns` (Java `SendEnterIns`).
    SendEnterIns,
    /// `SetPropertyLateIns` (Java `SetPropertyLateIns`).
    SetPropertyLateIns,
    /// `SweepIns` (Java `SweepIns`).
    SweepIns,
    /// `VerifyOpIns` (Java `VerifyOpIns`).
    VerifyOpIns,
    /// `VerifyPassIns` (Java `VerifyPassIns`).
    VerifyPassIns,
    /// `WbIns` (Java `WbIns`).
    WbIns,
}

impl InsBehavior for UnknownBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::AbsJumpIns => super::abs_jump_ins::AbsJumpIns.definition(),
            Self::AddDIns => super::add_d_ins::AddDIns.definition(),
            Self::AllocIns => super::alloc_ins::AllocIns.definition(),
            Self::CallInterfaceIns => super::call_interface_ins::CallInterfaceIns.definition(),
            Self::CallSuperIdIns => super::call_super_id_ins::CallSuperIdIns.definition(),
            Self::CodeGenOpIns => super::code_gen_op_ins::CodeGenOpIns.definition(),
            Self::ConcatIns => super::concat_ins::ConcatIns.definition(),
            Self::DecodeIns => super::decode_ins::DecodeIns.definition(),
            Self::DelDescendantsIns => super::del_descendants_ins::DelDescendantsIns.definition(),
            Self::DeletePropertyLateIns => {
                super::delete_property_late_ins::DeletePropertyLateIns.definition()
            }
            Self::DoubleToAtomIns => super::double_to_atom_ins::DoubleToAtomIns.definition(),
            Self::FindPropGlobalIns => super::find_prop_global_ins::FindPropGlobalIns.definition(),
            Self::FindPropGlobalStrictIns => {
                super::find_prop_global_strict_ins::FindPropGlobalStrictIns.definition()
            }
            Self::GetPropertyLateIns => {
                super::get_property_late_ins::GetPropertyLateIns.definition()
            }
            Self::InvalidIns => super::invalid_ins::InvalidIns.definition(),
            Self::MarkIns => super::mark_ins::MarkIns.definition(),
            Self::PrologueIns => super::prologue_ins::PrologueIns.definition(),
            Self::PushConstantIns => super::push_constant_ins::PushConstantIns.definition(),
            Self::SendEnterIns => super::send_enter_ins::SendEnterIns.definition(),
            Self::SetPropertyLateIns => {
                super::set_property_late_ins::SetPropertyLateIns.definition()
            }
            Self::SweepIns => super::sweep_ins::SweepIns.definition(),
            Self::VerifyOpIns => super::verify_op_ins::VerifyOpIns.definition(),
            Self::VerifyPassIns => super::verify_pass_ins::VerifyPassIns.definition(),
            Self::WbIns => super::wb_ins::WbIns.definition(),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::CallInterfaceIns | Self::CallSuperIdIns | Self::InvalidIns => {
                self.definition().stack_pop
            }
            Self::AbsJumpIns => super::abs_jump_ins::AbsJumpIns.stack_pop_count(ins, abc),
            Self::AddDIns => super::add_d_ins::AddDIns.stack_pop_count(ins, abc),
            Self::AllocIns => super::alloc_ins::AllocIns.stack_pop_count(ins, abc),
            Self::CodeGenOpIns => super::code_gen_op_ins::CodeGenOpIns.stack_pop_count(ins, abc),
            Self::ConcatIns => super::concat_ins::ConcatIns.stack_pop_count(ins, abc),
            Self::DecodeIns => super::decode_ins::DecodeIns.stack_pop_count(ins, abc),
            Self::DelDescendantsIns => {
                super::del_descendants_ins::DelDescendantsIns.stack_pop_count(ins, abc)
            }
            Self::DeletePropertyLateIns => {
                super::delete_property_late_ins::DeletePropertyLateIns.stack_pop_count(ins, abc)
            }
            Self::DoubleToAtomIns => {
                super::double_to_atom_ins::DoubleToAtomIns.stack_pop_count(ins, abc)
            }
            Self::FindPropGlobalIns => {
                super::find_prop_global_ins::FindPropGlobalIns.stack_pop_count(ins, abc)
            }
            Self::FindPropGlobalStrictIns => {
                super::find_prop_global_strict_ins::FindPropGlobalStrictIns
                    .stack_pop_count(ins, abc)
            }
            Self::GetPropertyLateIns => {
                super::get_property_late_ins::GetPropertyLateIns.stack_pop_count(ins, abc)
            }
            Self::MarkIns => super::mark_ins::MarkIns.stack_pop_count(ins, abc),
            Self::PrologueIns => super::prologue_ins::PrologueIns.stack_pop_count(ins, abc),
            Self::PushConstantIns => {
                super::push_constant_ins::PushConstantIns.stack_pop_count(ins, abc)
            }
            Self::SendEnterIns => super::send_enter_ins::SendEnterIns.stack_pop_count(ins, abc),
            Self::SetPropertyLateIns => {
                super::set_property_late_ins::SetPropertyLateIns.stack_pop_count(ins, abc)
            }
            Self::SweepIns => super::sweep_ins::SweepIns.stack_pop_count(ins, abc),
            Self::VerifyOpIns => super::verify_op_ins::VerifyOpIns.stack_pop_count(ins, abc),
            Self::VerifyPassIns => super::verify_pass_ins::VerifyPassIns.stack_pop_count(ins, abc),
            Self::WbIns => super::wb_ins::WbIns.stack_pop_count(ins, abc),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::CallInterfaceIns | Self::CallSuperIdIns | Self::InvalidIns => {
                self.definition().stack_push
            }
            Self::AbsJumpIns => super::abs_jump_ins::AbsJumpIns.stack_push_count(ins, abc),
            Self::AddDIns => super::add_d_ins::AddDIns.stack_push_count(ins, abc),
            Self::AllocIns => super::alloc_ins::AllocIns.stack_push_count(ins, abc),
            Self::CodeGenOpIns => super::code_gen_op_ins::CodeGenOpIns.stack_push_count(ins, abc),
            Self::ConcatIns => super::concat_ins::ConcatIns.stack_push_count(ins, abc),
            Self::DecodeIns => super::decode_ins::DecodeIns.stack_push_count(ins, abc),
            Self::DelDescendantsIns => {
                super::del_descendants_ins::DelDescendantsIns.stack_push_count(ins, abc)
            }
            Self::DeletePropertyLateIns => {
                super::delete_property_late_ins::DeletePropertyLateIns.stack_push_count(ins, abc)
            }
            Self::DoubleToAtomIns => {
                super::double_to_atom_ins::DoubleToAtomIns.stack_push_count(ins, abc)
            }
            Self::FindPropGlobalIns => {
                super::find_prop_global_ins::FindPropGlobalIns.stack_push_count(ins, abc)
            }
            Self::FindPropGlobalStrictIns => {
                super::find_prop_global_strict_ins::FindPropGlobalStrictIns
                    .stack_push_count(ins, abc)
            }
            Self::GetPropertyLateIns => {
                super::get_property_late_ins::GetPropertyLateIns.stack_push_count(ins, abc)
            }
            Self::MarkIns => super::mark_ins::MarkIns.stack_push_count(ins, abc),
            Self::PrologueIns => super::prologue_ins::PrologueIns.stack_push_count(ins, abc),
            Self::PushConstantIns => {
                super::push_constant_ins::PushConstantIns.stack_push_count(ins, abc)
            }
            Self::SendEnterIns => super::send_enter_ins::SendEnterIns.stack_push_count(ins, abc),
            Self::SetPropertyLateIns => {
                super::set_property_late_ins::SetPropertyLateIns.stack_push_count(ins, abc)
            }
            Self::SweepIns => super::sweep_ins::SweepIns.stack_push_count(ins, abc),
            Self::VerifyOpIns => super::verify_op_ins::VerifyOpIns.stack_push_count(ins, abc),
            Self::VerifyPassIns => super::verify_pass_ins::VerifyPassIns.stack_push_count(ins, abc),
            Self::WbIns => super::wb_ins::WbIns.stack_push_count(ins, abc),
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
            Self::GetPropertyLateIns => default_verify(&self.definition(), lda, constants, ins),
            Self::AbsJumpIns => super::abs_jump_ins::AbsJumpIns.verify(lda, constants, ins),
            Self::AddDIns => super::add_d_ins::AddDIns.verify(lda, constants, ins),
            Self::AllocIns => super::alloc_ins::AllocIns.verify(lda, constants, ins),
            Self::CallInterfaceIns => {
                super::call_interface_ins::CallInterfaceIns.verify(lda, constants, ins)
            }
            Self::CallSuperIdIns => {
                super::call_super_id_ins::CallSuperIdIns.verify(lda, constants, ins)
            }
            Self::CodeGenOpIns => super::code_gen_op_ins::CodeGenOpIns.verify(lda, constants, ins),
            Self::ConcatIns => super::concat_ins::ConcatIns.verify(lda, constants, ins),
            Self::DecodeIns => super::decode_ins::DecodeIns.verify(lda, constants, ins),
            Self::DelDescendantsIns => {
                super::del_descendants_ins::DelDescendantsIns.verify(lda, constants, ins)
            }
            Self::DeletePropertyLateIns => {
                super::delete_property_late_ins::DeletePropertyLateIns.verify(lda, constants, ins)
            }
            Self::DoubleToAtomIns => {
                super::double_to_atom_ins::DoubleToAtomIns.verify(lda, constants, ins)
            }
            Self::FindPropGlobalIns => {
                super::find_prop_global_ins::FindPropGlobalIns.verify(lda, constants, ins)
            }
            Self::FindPropGlobalStrictIns => {
                super::find_prop_global_strict_ins::FindPropGlobalStrictIns
                    .verify(lda, constants, ins)
            }
            Self::InvalidIns => super::invalid_ins::InvalidIns.verify(lda, constants, ins),
            Self::MarkIns => super::mark_ins::MarkIns.verify(lda, constants, ins),
            Self::PrologueIns => super::prologue_ins::PrologueIns.verify(lda, constants, ins),
            Self::PushConstantIns => {
                super::push_constant_ins::PushConstantIns.verify(lda, constants, ins)
            }
            Self::SendEnterIns => super::send_enter_ins::SendEnterIns.verify(lda, constants, ins),
            Self::SetPropertyLateIns => {
                super::set_property_late_ins::SetPropertyLateIns.verify(lda, constants, ins)
            }
            Self::SweepIns => super::sweep_ins::SweepIns.verify(lda, constants, ins),
            Self::VerifyOpIns => super::verify_op_ins::VerifyOpIns.verify(lda, constants, ins),
            Self::VerifyPassIns => {
                super::verify_pass_ins::VerifyPassIns.verify(lda, constants, ins)
            }
            Self::WbIns => super::wb_ins::WbIns.verify(lda, constants, ins),
        }
    }
}
