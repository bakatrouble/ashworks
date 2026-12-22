// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class-item helpers split from `class_action_item`
//! for the layout limit: `this` detection,
//! uninitialized-var detection, print-obfuscated
//! marking.

use super::super::get_member_action_item::GetMemberActionItem;
use super::super::get_variable_action_item::GetVariableActionItem;
use super::super::set_member_action_item::SetMemberActionItem;

/// Java `isThis` check: a `VariableActionItem` named
/// `this`.
fn is_this(item: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(item, |item| {
        item.as_any()
            .downcast_ref::<crate::flash::action::parser::script::variable_action_item::VariableActionItem>()
            .is_some_and(|var| var.get_variable_name() == "this")
    })
    .unwrap_or_default()
}

pub(super) fn detect_uninitialized_vars(
    item_id: crate::graph::item_arena::ItemId,
    ret: &mut Vec<crate::graph::item_arena::ItemId>,
) {
    let subs = crate::graph::item_arena::with_item(item_id, |item| {
        if let Some(member) = item.as_any().downcast_ref::<GetMemberActionItem>()
            && is_this(member.object)
        {
            ret.push(member.member_name);
        }
        if let Some(member) = item.as_any().downcast_ref::<SetMemberActionItem>()
            && is_this(member.object)
        {
            ret.push(member.object_name);
        }
        item.get_all_sub_items()
    })
    .unwrap_or_default();
    for sub in subs {
        detect_uninitialized_vars(sub, ret);
    }
}

pub(super) fn make_print_obfuscated(root: crate::graph::item_arena::ItemId) {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let object_id = crate::graph::item_arena::with_item_mut(id, |current| {
            if let Some(member) = current.as_any_mut().downcast_mut::<GetMemberActionItem>() {
                member.print_obfuscated_member_name = true;
                Some(member.object)
            } else if let Some(variable) =
                current.as_any_mut().downcast_mut::<GetVariableActionItem>()
            {
                variable.print_obfuscated_name = true;
                None
            } else {
                None
            }
        })
        .flatten();
        if let Some(object_id) = object_id {
            stack.push(object_id);
        }
    }
}
