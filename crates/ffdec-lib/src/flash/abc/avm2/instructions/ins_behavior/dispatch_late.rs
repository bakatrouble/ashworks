// SPDX-License-Identifier: LGPL-3.0-or-later
//! Subpackage dispatch split from `ins_behavior`
//! (deprecated/floatsupport/decimalsupport/unknown
//! `other/` behaviors; same table as
//! [`super::behavior_for`]).

use super::InsBehavior;
use super::avm2_instructions;
use crate::flash::abc::avm2::instructions::other;

/// Subpackage dispatch (split of
/// [`super::behavior_for`] for the line gate).
#[must_use]
pub fn behavior_for_subpackages(code: i32) -> Option<&'static dyn InsBehavior> {
    match code {
        avm2_instructions::CoerceB => Some(&other::deprecated::coerce_b_ins::CoerceBIns),
        avm2_instructions::CoerceI => Some(&other::deprecated::coerce_i_ins::CoerceIIns),
        avm2_instructions::CoerceD => Some(&other::deprecated::coerce_d_ins::CoerceDIns),
        avm2_instructions::CoerceU => Some(&other::deprecated::coerce_u_ins::CoerceUIns),
        avm2_instructions::ConvertF => Some(&other::floatsupport::convert_f_ins::ConvertFIns),
        avm2_instructions::ConvertF4 => Some(&other::floatsupport::convert_f4_ins::ConvertF4Ins),
        avm2_instructions::Lf32x4 => Some(&other::floatsupport::lf32x4_ins::Lf32x4Ins),
        avm2_instructions::PushFloat => Some(&other::floatsupport::push_float_ins::PushFloatIns),
        avm2_instructions::PushFloat4 => Some(&other::floatsupport::push_float4_ins::PushFloat4Ins),
        avm2_instructions::Sf32x4 => Some(&other::floatsupport::sf32x4_ins::Sf32x4Ins),
        avm2_instructions::UnPlus => Some(&other::floatsupport::un_plus_ins::UnPlusIns),
        avm2_instructions::AddP => Some(&other::decimalsupport::add_p_ins::AddPIns),
        avm2_instructions::SubtractP => Some(&other::decimalsupport::subtract_p_ins::SubtractPIns),
        avm2_instructions::MultiplyP => Some(&other::decimalsupport::multiply_p_ins::MultiplyPIns),
        avm2_instructions::DivideP => Some(&other::decimalsupport::divide_p_ins::DividePIns),
        avm2_instructions::ModuloP => Some(&other::decimalsupport::modulo_p_ins::ModuloPIns),
        avm2_instructions::NegateP => Some(&other::decimalsupport::negate_p_ins::NegatePIns),
        avm2_instructions::IncrementP => {
            Some(&other::decimalsupport::increment_p_ins::IncrementPIns)
        }
        avm2_instructions::DecrementP => {
            Some(&other::decimalsupport::decrement_p_ins::DecrementPIns)
        }
        avm2_instructions::IncLocalP => Some(&other::decimalsupport::inc_local_p_ins::IncLocalPIns),
        avm2_instructions::DecLocalP => Some(&other::decimalsupport::dec_local_p_ins::DecLocalPIns),
        avm2_instructions::PushDecimal => {
            Some(&other::decimalsupport::push_decimal_ins::PushDecimalIns)
        }
        avm2_instructions::PushDNan => Some(&other::decimalsupport::push_dnan_ins::PushDNanIns),
        avm2_instructions::AbsJump => Some(&other::unknown::abs_jump_ins::AbsJumpIns),
        avm2_instructions::AddD => Some(&other::unknown::add_d_ins::AddDIns),
        avm2_instructions::Alloc => Some(&other::unknown::alloc_ins::AllocIns),
        avm2_instructions::CallInterface => {
            Some(&other::unknown::call_interface_ins::CallInterfaceIns)
        }
        avm2_instructions::CallSuperId => Some(&other::unknown::call_super_id_ins::CallSuperIdIns),
        avm2_instructions::CodeGenOp => Some(&other::unknown::code_gen_op_ins::CodeGenOpIns),
        avm2_instructions::Concat => Some(&other::unknown::concat_ins::ConcatIns),
        avm2_instructions::Decode => Some(&other::unknown::decode_ins::DecodeIns),
        avm2_instructions::DelDescendants => {
            Some(&other::unknown::del_descendants_ins::DelDescendantsIns)
        }
        avm2_instructions::DeletePropertyLate => {
            Some(&other::unknown::delete_property_late_ins::DeletePropertyLateIns)
        }
        avm2_instructions::DoubleToAtom => {
            Some(&other::unknown::double_to_atom_ins::DoubleToAtomIns)
        }
        avm2_instructions::Invalid => Some(&other::unknown::invalid_ins::InvalidIns),
        avm2_instructions::Mark => Some(&other::unknown::mark_ins::MarkIns),
        avm2_instructions::Prologue => Some(&other::unknown::prologue_ins::PrologueIns),
        avm2_instructions::SendEnter => Some(&other::unknown::send_enter_ins::SendEnterIns),
        avm2_instructions::SetPropertyLate => {
            Some(&other::unknown::set_property_late_ins::SetPropertyLateIns)
        }
        avm2_instructions::Sweep => Some(&other::unknown::sweep_ins::SweepIns),
        avm2_instructions::VerifyOp => Some(&other::unknown::verify_op_ins::VerifyOpIns),
        avm2_instructions::VerifyPass => Some(&other::unknown::verify_pass_ins::VerifyPassIns),
        avm2_instructions::Wb => Some(&other::unknown::wb_ins::WbIns),
        _ => None,
    }
}
