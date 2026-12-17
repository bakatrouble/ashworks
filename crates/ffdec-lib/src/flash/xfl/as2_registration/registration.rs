// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Object.registerClass` scan (Java
//! `As2ComponentConverter.hasRegistration`).

use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::component_definition::ComponentDefinition;
use crate::graph::graph_target_item::GraphTargetItem;

use super::literal::literal;
use super::tree_for;

/// Whether the character's init script registers
/// the component class (Java `hasRegistration`).
#[must_use]
pub fn has_registration(swf: &Swf, character_id: i32, definition: &ComponentDefinition) -> bool {
    for tag in &swf.tags {
        let ResolvedTag::DoInitAction(init) = tag else {
            continue;
        };
        if init.sprite_id != character_id {
            continue;
        }
        let Some(tree) = tree_for(init.actions(swf.version), swf.version, true) else {
            continue;
        };
        for item in &tree {
            if registration_matches(item.as_ref(), definition) {
                return true;
            }
        }
    }
    false
}

/// One top-level `Object.registerClass(...)` call
/// registering `definition` (Java loop body).
fn registration_matches(item: &dyn GraphTargetItem, definition: &ComponentDefinition) -> bool {
    let Some(call) = item.as_any().downcast_ref::<CallMethodActionItem>() else {
        return false;
    };
    let Some(script_object) = call
        .script_object
        .as_any()
        .downcast_ref::<GetVariableActionItem>()
    else {
        return false;
    };
    if literal(script_object.name.as_ref()).as_deref() != Some("Object")
        || literal(call.method_name.as_ref()).as_deref() != Some("registerClass")
        || call.arguments.len() != 2
        || literal(call.arguments[0].as_ref()).as_ref() != Some(&definition.export_name)
    {
        return false;
    }
    let target = call.arguments[1].as_ref();
    if definition.legacy
        && let Some(variable) = target.as_any().downcast_ref::<GetVariableActionItem>()
        && literal(variable.name.as_ref()).as_deref() == Some(definition.class_name.as_str())
    {
        return true;
    }
    if let Some(function) = target.as_any().downcast_ref::<CallFunctionActionItem>()
        && literal(function.function_name.as_ref()).as_deref() == Some("eval")
        && function.arguments.len() == 1
        && literal(function.arguments[0].as_ref()).as_deref()
            == Some(definition.class_name.as_str())
    {
        return true;
    }
    // Dotted path: GetVariable root + GetMember
    // chain (Java `members` list, prepend order).
    let mut members: Vec<String> = Vec::new();
    let mut current = target;
    let mut valid = true;
    while let Some(member) = current.as_any().downcast_ref::<GetMemberActionItem>() {
        if let Some(name) = literal(member.member_name.as_ref()) {
            members.insert(0, name);
        } else {
            valid = false;
            break;
        }
        current = member.object.as_ref();
    }
    if !valid {
        return false;
    }
    let Some(variable) = current.as_any().downcast_ref::<GetVariableActionItem>() else {
        return false;
    };
    let Some(root) = literal(variable.name.as_ref()) else {
        return false;
    };
    members.insert(0, root);
    members.join(".") == definition.class_name
}
