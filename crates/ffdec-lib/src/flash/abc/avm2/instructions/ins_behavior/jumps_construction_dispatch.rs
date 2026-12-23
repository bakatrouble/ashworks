// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jumps + construction + executing dispatch split
//! from `ins_behavior` (same table as
//! [`super::behavior_for`]).

use super::InsBehavior;
use super::avm2_instructions;
use crate::flash::abc::avm2::instructions::alchemy;
use crate::flash::abc::avm2::instructions::construction;
use crate::flash::abc::avm2::instructions::debug;
use crate::flash::abc::avm2::instructions::executing;
use crate::flash::abc::avm2::instructions::jumps;
use crate::flash::abc::avm2::instructions::other;
use crate::flash::abc::avm2::instructions::xml;

/// Jumps + construction + executing dispatch (split of
/// [`super::behavior_for`] for the line gate).
#[must_use]
pub fn behavior_for_jumps_construction(code: i32) -> Option<&'static dyn InsBehavior> {
    match code {
        avm2_instructions::Jump => Some(&jumps::JumpsBehavior::JumpIns),
        avm2_instructions::IfTrue => Some(&jumps::JumpsBehavior::IfTrueIns),
        avm2_instructions::IfFalse => Some(&jumps::JumpsBehavior::IfFalseIns),
        avm2_instructions::IfEq => Some(&jumps::JumpsBehavior::IfEqIns),
        avm2_instructions::IfNe => Some(&jumps::JumpsBehavior::IfNeIns),
        avm2_instructions::IfLt => Some(&jumps::JumpsBehavior::IfLtIns),
        avm2_instructions::IfLe => Some(&jumps::JumpsBehavior::IfLeIns),
        avm2_instructions::IfGt => Some(&jumps::JumpsBehavior::IfGtIns),
        avm2_instructions::IfGe => Some(&jumps::JumpsBehavior::IfGeIns),
        avm2_instructions::IfStrictEq => Some(&jumps::JumpsBehavior::IfStrictEqIns),
        avm2_instructions::IfStrictNe => Some(&jumps::JumpsBehavior::IfStrictNeIns),
        avm2_instructions::IfNLt => Some(&jumps::JumpsBehavior::IfNLtIns),
        avm2_instructions::IfNLe => Some(&jumps::JumpsBehavior::IfNLeIns),
        avm2_instructions::IfNGt => Some(&jumps::JumpsBehavior::IfNGtIns),
        avm2_instructions::IfNGe => Some(&jumps::JumpsBehavior::IfNGeIns),
        avm2_instructions::LookupSwitch => Some(&jumps::JumpsBehavior::LookupSwitchIns),
        avm2_instructions::Construct => Some(&construction::ConstructionBehavior::ConstructIns),
        avm2_instructions::ConstructProp => {
            Some(&construction::ConstructionBehavior::ConstructPropIns)
        }
        avm2_instructions::ConstructSuper => {
            Some(&construction::ConstructionBehavior::ConstructSuperIns)
        }
        avm2_instructions::NewActivation => {
            Some(&construction::ConstructionBehavior::NewActivationIns)
        }
        avm2_instructions::NewArray => Some(&construction::ConstructionBehavior::NewArrayIns),
        avm2_instructions::NewCatch => Some(&construction::ConstructionBehavior::NewCatchIns),
        avm2_instructions::NewClass => Some(&construction::ConstructionBehavior::NewClassIns),
        avm2_instructions::NewFunction => Some(&construction::ConstructionBehavior::NewFunctionIns),
        avm2_instructions::NewObject => Some(&construction::ConstructionBehavior::NewObjectIns),
        avm2_instructions::Call => Some(&executing::ExecutingBehavior::CallIns),
        avm2_instructions::CallMethod => Some(&executing::ExecutingBehavior::CallMethodIns),
        avm2_instructions::CallStatic => Some(&executing::ExecutingBehavior::CallStaticIns),
        avm2_instructions::CallSuper => Some(&executing::ExecutingBehavior::CallSuperIns),
        avm2_instructions::CallProperty => Some(&executing::ExecutingBehavior::CallPropertyIns),
        avm2_instructions::CallPropLex => Some(&executing::ExecutingBehavior::CallPropLexIns),
        avm2_instructions::CallSuperVoid => Some(&executing::ExecutingBehavior::CallSuperVoidIns),
        avm2_instructions::CallPropVoid => Some(&executing::ExecutingBehavior::CallPropVoidIns),
        avm2_instructions::Debug => Some(&debug::DebugBehavior::DebugIns),
        avm2_instructions::DebugLine => Some(&debug::DebugBehavior::DebugLineIns),
        avm2_instructions::DebugFile => Some(&debug::DebugBehavior::DebugFileIns),
        avm2_instructions::CheckFilter => Some(&xml::XmlBehavior::CheckFilterIns),
        avm2_instructions::DXNS => Some(&xml::XmlBehavior::DxnsIns),
        avm2_instructions::DXNSLate => Some(&xml::XmlBehavior::DxnsLateIns),
        avm2_instructions::EscXElem => Some(&xml::XmlBehavior::EscXElemIns),
        avm2_instructions::EscXAttr => Some(&xml::XmlBehavior::EscXAttrIns),
        avm2_instructions::Li8 => Some(&alchemy::AlchemyBehavior::Li8),
        avm2_instructions::Li16 => Some(&alchemy::AlchemyBehavior::Li16),
        avm2_instructions::Li32 => Some(&alchemy::AlchemyBehavior::Li32),
        avm2_instructions::Lf32 => Some(&alchemy::AlchemyBehavior::Lf32),
        avm2_instructions::Lf64 => Some(&alchemy::AlchemyBehavior::Lf64),
        avm2_instructions::Si8 => Some(&alchemy::AlchemyBehavior::Si8),
        avm2_instructions::Si16 => Some(&alchemy::AlchemyBehavior::Si16),
        avm2_instructions::Si32 => Some(&alchemy::AlchemyBehavior::Si32),
        avm2_instructions::Sf32 => Some(&alchemy::AlchemyBehavior::Sf32),
        avm2_instructions::Sf64 => Some(&alchemy::AlchemyBehavior::Sf64),
        avm2_instructions::Sxi1 => Some(&alchemy::AlchemyBehavior::Sxi1),
        avm2_instructions::Sxi8 => Some(&alchemy::AlchemyBehavior::Sxi8),
        avm2_instructions::Sxi16 => Some(&alchemy::AlchemyBehavior::Sxi16),
        avm2_instructions::Bkpt => Some(&other::OtherBehavior::BkptIns),
        avm2_instructions::BkptLine => Some(&other::OtherBehavior::BkptLineIns),
        avm2_instructions::Label => Some(&other::OtherBehavior::LabelIns),
        avm2_instructions::Nop => Some(&other::OtherBehavior::NopIns),
        avm2_instructions::Timestamp => Some(&other::OtherBehavior::TimestampIns),
        avm2_instructions::Throw => Some(&other::OtherBehavior::ThrowIns),
        avm2_instructions::ReturnValue => Some(&other::OtherBehavior::ReturnValueIns),
        avm2_instructions::ReturnVoid => Some(&other::OtherBehavior::ReturnVoidIns),
        avm2_instructions::FindProperty => Some(&other::OtherBehavior::FindPropertyIns),
        avm2_instructions::FindPropertyStrict => Some(&other::OtherBehavior::FindPropertyStrictIns),
        avm2_instructions::FindDef => Some(&other::OtherBehavior::FindDefIns),
        avm2_instructions::DeleteProperty => Some(&other::OtherBehavior::DeletePropertyIns),
        avm2_instructions::GetDescendants => Some(&other::OtherBehavior::GetDescendantsIns),
        avm2_instructions::GetGlobalScope => Some(&other::OtherBehavior::GetGlobalScopeIns),
        avm2_instructions::GetGlobalSlot => Some(&other::OtherBehavior::GetGlobalSlotIns),
        avm2_instructions::GetOuterScope => Some(&other::OtherBehavior::GetOuterScopeIns),
        avm2_instructions::GetScopeObject => Some(&other::OtherBehavior::GetScopeObjectIns),
        avm2_instructions::GetSlot => Some(&other::OtherBehavior::GetSlotIns),
        avm2_instructions::GetSuper => Some(&other::OtherBehavior::GetSuperIns),
        avm2_instructions::HasNext => Some(&other::OtherBehavior::HasNextIns),
        avm2_instructions::HasNext2 => Some(&other::OtherBehavior::HasNext2Ins),
        avm2_instructions::In => Some(&other::OtherBehavior::InIns),
        avm2_instructions::NextName => Some(&other::OtherBehavior::NextNameIns),
        avm2_instructions::NextValue => Some(&other::OtherBehavior::NextValueIns),
        avm2_instructions::GetProperty => Some(&other::OtherBehavior::GetPropertyIns),
        avm2_instructions::GetLex => Some(&other::OtherBehavior::GetLexIns),
        avm2_instructions::SetSuper => Some(&other::OtherBehavior::SetSuperIns),
        avm2_instructions::SetProperty => {
            Some(&other::set_property_ins::SetPropertyBehavior::SetPropertyIns)
        }
        avm2_instructions::InitProperty => {
            Some(&other::set_property_ins::SetPropertyBehavior::InitPropertyIns)
        }
        avm2_instructions::SetSlot => Some(&other::OtherBehavior::SetSlotIns),
        avm2_instructions::SetGlobalSlot => Some(&other::OtherBehavior::SetGlobalSlotIns),
        _ => super::subpackage_dispatch::behavior_for_subpackages(code),
    }
}
