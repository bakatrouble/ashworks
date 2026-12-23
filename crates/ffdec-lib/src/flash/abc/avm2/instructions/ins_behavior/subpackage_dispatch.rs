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
        avm2_instructions::CoerceB => Some(&other::deprecated::DeprecatedBehavior::CoerceBIns),
        avm2_instructions::CoerceI => Some(&other::deprecated::DeprecatedBehavior::CoerceIIns),
        avm2_instructions::CoerceD => Some(&other::deprecated::DeprecatedBehavior::CoerceDIns),
        avm2_instructions::CoerceU => Some(&other::deprecated::DeprecatedBehavior::CoerceUIns),
        avm2_instructions::ConvertF => {
            Some(&other::floatsupport::FloatsupportBehavior::ConvertFIns)
        }
        avm2_instructions::ConvertF4 => {
            Some(&other::floatsupport::FloatsupportBehavior::ConvertF4Ins)
        }
        avm2_instructions::Lf32x4 => Some(&other::floatsupport::FloatsupportBehavior::Lf32x4Ins),
        avm2_instructions::PushFloat => {
            Some(&other::floatsupport::FloatsupportBehavior::PushFloatIns)
        }
        avm2_instructions::PushFloat4 => {
            Some(&other::floatsupport::FloatsupportBehavior::PushFloat4Ins)
        }
        avm2_instructions::Sf32x4 => Some(&other::floatsupport::FloatsupportBehavior::Sf32x4Ins),
        avm2_instructions::UnPlus => Some(&other::floatsupport::FloatsupportBehavior::UnPlusIns),
        avm2_instructions::AddP => Some(&other::decimalsupport::DecimalsupportBehavior::AddPIns),
        avm2_instructions::SubtractP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::SubtractPIns)
        }
        avm2_instructions::MultiplyP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::MultiplyPIns)
        }
        avm2_instructions::DivideP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::DividePIns)
        }
        avm2_instructions::ModuloP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::ModuloPIns)
        }
        avm2_instructions::NegateP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::NegatePIns)
        }
        avm2_instructions::IncrementP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::IncrementPIns)
        }
        avm2_instructions::DecrementP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::DecrementPIns)
        }
        avm2_instructions::IncLocalP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::IncLocalPIns)
        }
        avm2_instructions::DecLocalP => {
            Some(&other::decimalsupport::DecimalsupportBehavior::DecLocalPIns)
        }
        avm2_instructions::PushDecimal => {
            Some(&other::decimalsupport::DecimalsupportBehavior::PushDecimalIns)
        }
        avm2_instructions::PushDNan => {
            Some(&other::decimalsupport::DecimalsupportBehavior::PushDNanIns)
        }
        avm2_instructions::AbsJump => Some(&other::unknown::UnknownBehavior::AbsJumpIns),
        avm2_instructions::AddD => Some(&other::unknown::UnknownBehavior::AddDIns),
        avm2_instructions::Alloc => Some(&other::unknown::UnknownBehavior::AllocIns),
        avm2_instructions::CallInterface => {
            Some(&other::unknown::UnknownBehavior::CallInterfaceIns)
        }
        avm2_instructions::CallSuperId => Some(&other::unknown::UnknownBehavior::CallSuperIdIns),
        avm2_instructions::CodeGenOp => Some(&other::unknown::UnknownBehavior::CodeGenOpIns),
        avm2_instructions::Concat => Some(&other::unknown::UnknownBehavior::ConcatIns),
        avm2_instructions::Decode => Some(&other::unknown::UnknownBehavior::DecodeIns),
        avm2_instructions::DelDescendants => {
            Some(&other::unknown::UnknownBehavior::DelDescendantsIns)
        }
        avm2_instructions::DeletePropertyLate => {
            Some(&other::unknown::UnknownBehavior::DeletePropertyLateIns)
        }
        avm2_instructions::DoubleToAtom => Some(&other::unknown::UnknownBehavior::DoubleToAtomIns),
        avm2_instructions::Invalid => Some(&other::unknown::UnknownBehavior::InvalidIns),
        avm2_instructions::Mark => Some(&other::unknown::UnknownBehavior::MarkIns),
        avm2_instructions::Prologue => Some(&other::unknown::UnknownBehavior::PrologueIns),
        avm2_instructions::SendEnter => Some(&other::unknown::UnknownBehavior::SendEnterIns),
        avm2_instructions::SetPropertyLate => {
            Some(&other::unknown::UnknownBehavior::SetPropertyLateIns)
        }
        avm2_instructions::Sweep => Some(&other::unknown::UnknownBehavior::SweepIns),
        avm2_instructions::VerifyOp => Some(&other::unknown::UnknownBehavior::VerifyOpIns),
        avm2_instructions::VerifyPass => Some(&other::unknown::UnknownBehavior::VerifyPassIns),
        avm2_instructions::Wb => Some(&other::unknown::UnknownBehavior::WbIns),
        _ => None,
    }
}
