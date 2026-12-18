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
        avm2_instructions::Bkpt => Some(&other::bkpt_ins::BkptIns),
        avm2_instructions::BkptLine => Some(&other::bkpt_line_ins::BkptLineIns),
        avm2_instructions::Label => Some(&other::label_ins::LabelIns),
        avm2_instructions::Nop => Some(&other::nop_ins::NopIns),
        avm2_instructions::Timestamp => Some(&other::timestamp_ins::TimestampIns),
        avm2_instructions::Throw => Some(&other::throw_ins::ThrowIns),
        avm2_instructions::ReturnValue => Some(&other::return_value_ins::ReturnValueIns),
        avm2_instructions::ReturnVoid => Some(&other::return_void_ins::ReturnVoidIns),
        avm2_instructions::FindProperty => Some(&other::find_property_ins::FindPropertyIns),
        avm2_instructions::FindPropertyStrict => {
            Some(&other::find_property_strict_ins::FindPropertyStrictIns)
        }
        avm2_instructions::FindDef => Some(&other::find_def_ins::FindDefIns),
        avm2_instructions::DeleteProperty => Some(&other::delete_property_ins::DeletePropertyIns),
        avm2_instructions::GetDescendants => Some(&other::get_descendants_ins::GetDescendantsIns),
        avm2_instructions::GetGlobalScope => Some(&other::get_global_scope_ins::GetGlobalScopeIns),
        avm2_instructions::GetGlobalSlot => Some(&other::get_global_slot_ins::GetGlobalSlotIns),
        avm2_instructions::GetOuterScope => Some(&other::get_outer_scope_ins::GetOuterScopeIns),
        avm2_instructions::GetScopeObject => Some(&other::get_scope_object_ins::GetScopeObjectIns),
        avm2_instructions::GetSlot => Some(&other::get_slot_ins::GetSlotIns),
        avm2_instructions::GetSuper => Some(&other::get_super_ins::GetSuperIns),
        avm2_instructions::HasNext => Some(&other::has_next_ins::HasNextIns),
        avm2_instructions::HasNext2 => Some(&other::has_next2_ins::HasNext2Ins),
        avm2_instructions::In => Some(&other::in_ins::InIns),
        avm2_instructions::NextName => Some(&other::next_name_ins::NextNameIns),
        avm2_instructions::NextValue => Some(&other::next_value_ins::NextValueIns),
        avm2_instructions::GetProperty => Some(&other::get_property_ins::GetPropertyIns),
        avm2_instructions::GetLex => Some(&other::get_lex_ins::GetLexIns),
        avm2_instructions::SetSuper => Some(&other::set_super_ins::SetSuperIns),
        avm2_instructions::SetProperty => Some(&other::set_property_ins::SetPropertyIns),
        avm2_instructions::InitProperty => {
            Some(&other::set_property_ins::init_property_ins::InitPropertyIns)
        }
        avm2_instructions::SetSlot => Some(&other::set_slot_ins::SetSlotIns),
        avm2_instructions::SetGlobalSlot => Some(&other::set_global_slot_ins::SetGlobalSlotIns),
        _ => super::dispatch_late::behavior_for_subpackages(code),
    }
}
