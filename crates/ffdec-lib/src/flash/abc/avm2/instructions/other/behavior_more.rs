// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-264 S5: moved OtherBehavior dispatch methods (layout gate).
use super::OtherBehavior;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use abc::structured::Abc;
#[allow(unused_imports, reason = "dispatch signatures vary by method")]
pub(super) fn stack_pop_count(s: OtherBehavior, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
    match s {
        OtherBehavior::BkptIns
        | OtherBehavior::BkptLineIns
        | OtherBehavior::FindDefIns
        | OtherBehavior::GetGlobalScopeIns
        | OtherBehavior::GetGlobalSlotIns
        | OtherBehavior::GetLexIns
        | OtherBehavior::GetScopeObjectIns
        | OtherBehavior::HasNext2Ins
        | OtherBehavior::LabelIns
        | OtherBehavior::NopIns
        | OtherBehavior::ReturnVoidIns
        | OtherBehavior::TimestampIns => s.definition().stack_pop,
        OtherBehavior::DeletePropertyIns => {
            super::delete_property_ins::DeletePropertyIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::FindPropertyIns => {
            super::find_property_ins::FindPropertyIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::FindPropertyStrictIns => {
            super::find_property_strict_ins::FindPropertyStrictIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::GetDescendantsIns => {
            super::get_descendants_ins::GetDescendantsIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::GetOuterScopeIns => {
            super::get_outer_scope_ins::GetOuterScopeIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::GetPropertyIns => {
            super::get_property_ins::GetPropertyIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::GetSlotIns => super::get_slot_ins::GetSlotIns.stack_pop_count(ins, abc),
        OtherBehavior::GetSuperIns => super::get_super_ins::GetSuperIns.stack_pop_count(ins, abc),
        OtherBehavior::HasNextIns => super::has_next_ins::HasNextIns.stack_pop_count(ins, abc),
        OtherBehavior::InIns => super::in_ins::InIns.stack_pop_count(ins, abc),
        OtherBehavior::NextNameIns => super::next_name_ins::NextNameIns.stack_pop_count(ins, abc),
        OtherBehavior::NextValueIns => {
            super::next_value_ins::NextValueIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::ReturnValueIns => {
            super::return_value_ins::ReturnValueIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::SetGlobalSlotIns => {
            super::set_global_slot_ins::SetGlobalSlotIns.stack_pop_count(ins, abc)
        }
        OtherBehavior::SetSlotIns => super::set_slot_ins::SetSlotIns.stack_pop_count(ins, abc),
        OtherBehavior::SetSuperIns => super::set_super_ins::SetSuperIns.stack_pop_count(ins, abc),
        OtherBehavior::ThrowIns => super::throw_ins::ThrowIns.stack_pop_count(ins, abc),
    }
}

pub(super) fn stack_push_count(s: OtherBehavior, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
    match s {
        OtherBehavior::BkptIns
        | OtherBehavior::BkptLineIns
        | OtherBehavior::FindDefIns
        | OtherBehavior::LabelIns
        | OtherBehavior::NopIns
        | OtherBehavior::ReturnValueIns
        | OtherBehavior::ReturnVoidIns
        | OtherBehavior::SetGlobalSlotIns
        | OtherBehavior::SetSlotIns
        | OtherBehavior::SetSuperIns
        | OtherBehavior::ThrowIns
        | OtherBehavior::TimestampIns => s.definition().stack_push,
        OtherBehavior::DeletePropertyIns => {
            super::delete_property_ins::DeletePropertyIns.stack_push_count(ins, abc)
        }
        OtherBehavior::FindPropertyIns => {
            super::find_property_ins::FindPropertyIns.stack_push_count(ins, abc)
        }
        OtherBehavior::FindPropertyStrictIns => {
            super::find_property_strict_ins::FindPropertyStrictIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetDescendantsIns => {
            super::get_descendants_ins::GetDescendantsIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetGlobalScopeIns => {
            super::get_global_scope_ins::GetGlobalScopeIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetGlobalSlotIns => {
            super::get_global_slot_ins::GetGlobalSlotIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetLexIns => super::get_lex_ins::GetLexIns.stack_push_count(ins, abc),
        OtherBehavior::GetOuterScopeIns => {
            super::get_outer_scope_ins::GetOuterScopeIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetPropertyIns => {
            super::get_property_ins::GetPropertyIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetScopeObjectIns => {
            super::get_scope_object_ins::GetScopeObjectIns.stack_push_count(ins, abc)
        }
        OtherBehavior::GetSlotIns => super::get_slot_ins::GetSlotIns.stack_push_count(ins, abc),
        OtherBehavior::GetSuperIns => super::get_super_ins::GetSuperIns.stack_push_count(ins, abc),
        OtherBehavior::HasNext2Ins => super::has_next2_ins::HasNext2Ins.stack_push_count(ins, abc),
        OtherBehavior::HasNextIns => super::has_next_ins::HasNextIns.stack_push_count(ins, abc),
        OtherBehavior::InIns => super::in_ins::InIns.stack_push_count(ins, abc),
        OtherBehavior::NextNameIns => super::next_name_ins::NextNameIns.stack_push_count(ins, abc),
        OtherBehavior::NextValueIns => {
            super::next_value_ins::NextValueIns.stack_push_count(ins, abc)
        }
    }
}

pub(super) fn translate(s: OtherBehavior, ctx: &mut InsTranslateCtx) {
    match s {
        OtherBehavior::BkptIns
        | OtherBehavior::BkptLineIns
        | OtherBehavior::LabelIns
        | OtherBehavior::NopIns
        | OtherBehavior::TimestampIns => (),
        OtherBehavior::DeletePropertyIns => {
            super::delete_property_ins::DeletePropertyIns.translate(ctx);
        }
        OtherBehavior::FindDefIns => super::find_def_ins::FindDefIns.translate(ctx),
        OtherBehavior::FindPropertyIns => super::find_property_ins::FindPropertyIns.translate(ctx),
        OtherBehavior::FindPropertyStrictIns => {
            super::find_property_strict_ins::FindPropertyStrictIns.translate(ctx);
        }
        OtherBehavior::GetDescendantsIns => {
            super::get_descendants_ins::GetDescendantsIns.translate(ctx);
        }
        OtherBehavior::GetGlobalScopeIns => {
            super::get_global_scope_ins::GetGlobalScopeIns.translate(ctx);
        }
        OtherBehavior::GetGlobalSlotIns => {
            super::get_global_slot_ins::GetGlobalSlotIns.translate(ctx);
        }
        OtherBehavior::GetLexIns => super::get_lex_ins::GetLexIns.translate(ctx),
        OtherBehavior::GetOuterScopeIns => {
            super::get_outer_scope_ins::GetOuterScopeIns.translate(ctx);
        }
        OtherBehavior::GetPropertyIns => super::get_property_ins::GetPropertyIns.translate(ctx),
        OtherBehavior::GetScopeObjectIns => {
            super::get_scope_object_ins::GetScopeObjectIns.translate(ctx);
        }
        OtherBehavior::GetSlotIns => super::get_slot_ins::GetSlotIns.translate(ctx),
        OtherBehavior::GetSuperIns => super::get_super_ins::GetSuperIns.translate(ctx),
        OtherBehavior::HasNext2Ins => super::has_next2_ins::HasNext2Ins.translate(ctx),
        OtherBehavior::HasNextIns => super::has_next_ins::HasNextIns.translate(ctx),
        OtherBehavior::InIns => super::in_ins::InIns.translate(ctx),
        OtherBehavior::NextNameIns => super::next_name_ins::NextNameIns.translate(ctx),
        OtherBehavior::NextValueIns => super::next_value_ins::NextValueIns.translate(ctx),
        OtherBehavior::ReturnValueIns => super::return_value_ins::ReturnValueIns.translate(ctx),
        OtherBehavior::ReturnVoidIns => super::return_void_ins::ReturnVoidIns.translate(ctx),
        OtherBehavior::SetGlobalSlotIns => {
            super::set_global_slot_ins::SetGlobalSlotIns.translate(ctx);
        }
        OtherBehavior::SetSlotIns => super::set_slot_ins::SetSlotIns.translate(ctx),
        OtherBehavior::SetSuperIns => super::set_super_ins::SetSuperIns.translate(ctx),
        OtherBehavior::ThrowIns => super::throw_ins::ThrowIns.translate(ctx),
    }
}
