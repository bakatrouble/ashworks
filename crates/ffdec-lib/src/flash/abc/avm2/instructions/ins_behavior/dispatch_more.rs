// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jumps + construction + executing dispatch split
//! from `ins_behavior` (same table as
//! [`super::behavior_for`]).

use super::InsBehavior;
use super::avm2_instructions;
use crate::flash::abc::avm2::instructions::construction;
use crate::flash::abc::avm2::instructions::debug;
use crate::flash::abc::avm2::instructions::executing;
use crate::flash::abc::avm2::instructions::jumps;
use crate::flash::abc::avm2::instructions::xml;

/// Jumps + construction + executing dispatch (split of
/// [`super::behavior_for`] for the line gate).
#[must_use]
pub fn behavior_for_jumps_construction(code: i32) -> Option<&'static dyn InsBehavior> {
    match code {
        avm2_instructions::Jump => Some(&jumps::jump_ins::JumpIns),
        avm2_instructions::IfTrue => Some(&jumps::if_true_ins::IfTrueIns),
        avm2_instructions::IfFalse => Some(&jumps::if_false_ins::IfFalseIns),
        avm2_instructions::IfEq => Some(&jumps::if_eq_ins::IfEqIns),
        avm2_instructions::IfNe => Some(&jumps::if_ne_ins::IfNeIns),
        avm2_instructions::IfLt => Some(&jumps::if_lt_ins::IfLtIns),
        avm2_instructions::IfLe => Some(&jumps::if_le_ins::IfLeIns),
        avm2_instructions::IfGt => Some(&jumps::if_gt_ins::IfGtIns),
        avm2_instructions::IfGe => Some(&jumps::if_ge_ins::IfGeIns),
        avm2_instructions::IfStrictEq => Some(&jumps::if_strict_eq_ins::IfStrictEqIns),
        avm2_instructions::IfStrictNe => Some(&jumps::if_strict_ne_ins::IfStrictNeIns),
        avm2_instructions::IfNLt => Some(&jumps::if_nlt_ins::IfNLtIns),
        avm2_instructions::IfNLe => Some(&jumps::if_nle_ins::IfNLeIns),
        avm2_instructions::IfNGt => Some(&jumps::if_ngt_ins::IfNGtIns),
        avm2_instructions::IfNGe => Some(&jumps::if_nge_ins::IfNGeIns),
        avm2_instructions::LookupSwitch => Some(&jumps::lookup_switch_ins::LookupSwitchIns),
        avm2_instructions::Construct => Some(&construction::construct_ins::ConstructIns),
        avm2_instructions::ConstructProp => {
            Some(&construction::construct_prop_ins::ConstructPropIns)
        }
        avm2_instructions::ConstructSuper => {
            Some(&construction::construct_super_ins::ConstructSuperIns)
        }
        avm2_instructions::NewActivation => {
            Some(&construction::new_activation_ins::NewActivationIns)
        }
        avm2_instructions::NewArray => Some(&construction::new_array_ins::NewArrayIns),
        avm2_instructions::NewCatch => Some(&construction::new_catch_ins::NewCatchIns),
        avm2_instructions::NewClass => Some(&construction::new_class_ins::NewClassIns),
        avm2_instructions::NewFunction => Some(&construction::new_function_ins::NewFunctionIns),
        avm2_instructions::NewObject => Some(&construction::new_object_ins::NewObjectIns),
        avm2_instructions::Call => Some(&executing::call_ins::CallIns),
        avm2_instructions::CallMethod => Some(&executing::call_method_ins::CallMethodIns),
        avm2_instructions::CallStatic => Some(&executing::call_static_ins::CallStaticIns),
        avm2_instructions::CallSuper => Some(&executing::call_super_ins::CallSuperIns),
        avm2_instructions::CallProperty => Some(&executing::call_property_ins::CallPropertyIns),
        avm2_instructions::CallPropLex => Some(&executing::call_prop_lex_ins::CallPropLexIns),
        avm2_instructions::CallSuperVoid => Some(&executing::call_super_void_ins::CallSuperVoidIns),
        avm2_instructions::CallPropVoid => Some(&executing::call_prop_void_ins::CallPropVoidIns),
        avm2_instructions::Debug => Some(&debug::debug_ins::DebugIns),
        avm2_instructions::DebugLine => Some(&debug::debug_line_ins::DebugLineIns),
        avm2_instructions::DebugFile => Some(&debug::debug_file_ins::DebugFileIns),
        avm2_instructions::CheckFilter => Some(&xml::check_filter_ins::CheckFilterIns),
        avm2_instructions::DXNS => Some(&xml::dxns_ins::DxnsIns),
        avm2_instructions::DXNSLate => Some(&xml::dxns_late_ins::DxnsLateIns),
        avm2_instructions::EscXElem => Some(&xml::esc_x_elem_ins::EscXElemIns),
        avm2_instructions::EscXAttr => Some(&xml::esc_x_attr_ins::EscXAttrIns),
        _ => None,
    }
}
