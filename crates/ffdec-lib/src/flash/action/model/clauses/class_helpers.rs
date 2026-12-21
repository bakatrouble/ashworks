// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class-item helpers split from `class_action_item`
//! for the layout limit: `this` detection,
//! uninitialized-var detection, print-obfuscated
//! marking.

use crate::graph::graph_target_item::GraphTargetItem;

use super::super::get_member_action_item::GetMemberActionItem;
use super::super::get_variable_action_item::GetVariableActionItem;
use super::super::set_member_action_item::SetMemberActionItem;

/// Java `isThis` check: a `VariableActionItem` named
/// `this`.
fn is_this(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<crate::flash::action::parser::script::variable_action_item::VariableActionItem>()
        .is_some_and(|var| var.get_variable_name() == "this")
}

pub(super) fn detect_uninitialized_vars(
    item: &dyn GraphTargetItem,
    ret: &mut Vec<crate::graph::item_arena::ItemId>,
) {
    if let Some(member) = item.as_any().downcast_ref::<GetMemberActionItem>()
        && is_this(&**crate::graph::unit_arena::must_rc(member.object))
    {
        ret.push(member.member_name);
    }
    if let Some(member) = item.as_any().downcast_ref::<SetMemberActionItem>()
        && is_this(&**crate::graph::unit_arena::must_rc(member.object))
    {
        ret.push(member.object_name);
    }
    for sub in item.get_all_sub_items() {
        detect_uninitialized_vars(&**crate::graph::unit_arena::must_rc(sub), ret);
    }
}

#[expect(
    clippy::expect_used,
    reason = "loop condition just checked the same downcast"
)]
pub(super) fn make_print_obfuscated(item: &mut dyn GraphTargetItem) {
    fn walk(current: &mut dyn GraphTargetItem) {
        if current
            .as_any()
            .downcast_ref::<GetMemberActionItem>()
            .is_some()
        {
            let member = current
                .as_any_mut()
                .downcast_mut::<GetMemberActionItem>()
                .expect("checked above");
            member.print_obfuscated_member_name = true;
            let object_id = member.object;
            crate::graph::item_arena::with_item_mut(object_id, walk);
            return;
        }
        if let Some(variable) = current.as_any_mut().downcast_mut::<GetVariableActionItem>() {
            variable.print_obfuscated_name = true;
        }
    }
    walk(item);
}
