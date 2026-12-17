// SPDX-License-Identifier: LGPL-3.0-or-later
//! `structureCopiedEnumerationKey` (split from
//! `for_in` for the layout gate).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;

use super::super::model::clauses::for_in_action_item::ForInActionItem;
use super::super::model::enumerate_action_item::EnumerateActionItem;
use super::super::model::enumerated_value_action_item::EnumeratedValueActionItem;
use super::super::model::operations::{EqActionItem, NeqActionItem};
use super::super::model::set_member_action_item::SetMemberActionItem;
use super::super::model::set_variable_action_item::SetVariableActionItem;
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::ActionGraph;
use super::for_in::{
    comparison_sides, enumerate_object_at, is_null_value, is_register_value, null_direct_value,
};

type ItemList = Vec<Box<dyn GraphTargetItem>>;

#[allow(
    clippy::too_many_lines,
    reason = "Java structureCopiedEnumerationKey ported as written"
)]
pub(super) fn structure_copied_enumeration_key(
    state: &ActionGraph,
    list: &mut ItemList,
    index: usize,
) -> bool {
    if index == 0 || index + 1 >= list.len() {
        return false;
    }
    if list[index - 1]
        .as_any()
        .downcast_ref::<EnumerateActionItem>()
        .is_none()
    {
        return false;
    }
    let Some(loop_item) = list[index].as_any().downcast_ref::<WhileItem>() else {
        return false;
    };
    let Some(drain_item) = list[index + 1].as_any().downcast_ref::<WhileItem>() else {
        return false;
    };
    let Some(body) = loop_item.commands.as_ref() else {
        return false;
    };
    let loop_expression_true = loop_item.expression.as_ref().is_some_and(|expr| {
        expr.len() == 1 && expr[0].as_any().downcast_ref::<TrueItem>().is_some()
    });
    if !loop_expression_true || body.len() < 4 {
        return false;
    }
    let Some(store) = body[0]
        .as_any()
        .downcast_ref::<PushItem>()
        .and_then(|push| push.value())
        .and_then(|value| value.as_any().downcast_ref::<StoreRegisterActionItem>())
    else {
        return false;
    };
    if store
        .value()
        .get_through_duplicate()
        .as_any()
        .downcast_ref::<EnumeratedValueActionItem>()
        .is_none()
    {
        return false;
    }
    let Some(end_check) = body[1].as_any().downcast_ref::<IfItem>() else {
        return false;
    };
    let Some(pop_item) = body[2]
        .as_any()
        .downcast_ref::<crate::graph::model::pop_item::PopItem>()
    else {
        return false;
    };
    if pop_item.resolved_value.is_some() {
        return false;
    }
    let assignment_is_set = body[3]
        .as_any()
        .downcast_ref::<SetVariableActionItem>()
        .is_some()
        || body[3]
            .as_any()
            .downcast_ref::<SetMemberActionItem>()
            .is_some();
    if !assignment_is_set {
        return false;
    }
    let drain_expression_neq = drain_item.expression.as_ref().is_some_and(|expr| {
        expr.len() == 1 && expr[0].as_any().downcast_ref::<NeqActionItem>().is_some()
    });
    let drain_commands_empty = drain_item
        .commands
        .as_ref()
        .is_none_or(std::vec::Vec::is_empty);
    if !drain_expression_neq || !drain_commands_empty {
        return false;
    }
    if !end_check.on_false.is_empty() || end_check.on_true.len() != 1 {
        return false;
    }
    let Some(break_item) = end_check.on_true[0].as_any().downcast_ref::<BreakItem>() else {
        return false;
    };
    if break_item.loop_id != loop_item.loop_ref().borrow().id {
        return false;
    }
    if end_check
        .expression
        .as_any()
        .downcast_ref::<EqActionItem>()
        .is_none()
    {
        return false;
    }
    let Some((eq_left, eq_right)) = comparison_sides(end_check.expression.as_ref()) else {
        return false;
    };
    let key: Box<dyn GraphTargetItem> = if is_null_value(eq_left.as_ref()) {
        eq_right.clone_box()
    } else if is_null_value(eq_right.as_ref()) {
        eq_left.clone_box()
    } else {
        return false;
    };
    let Some(assignment_value) =
        super::super::model::set_type_action_item::set_type_get_value(body[3].as_ref())
    else {
        return false;
    };
    let Some(drain_check) = drain_item.expression.as_ref().and_then(|expr| expr.first()) else {
        return false;
    };
    let Some((drain_left, drain_right)) = comparison_sides(drain_check.as_ref()) else {
        return false;
    };
    let drains_enumeration = (drain_left
        .as_any()
        .downcast_ref::<EnumeratedValueActionItem>()
        .is_some()
        && is_null_value(drain_right.as_ref()))
        || (drain_right
            .as_any()
            .downcast_ref::<EnumeratedValueActionItem>()
            .is_some()
            && is_null_value(drain_left.as_ref()));
    if store.register.name.is_some()
        || super::super::model::set_type_action_item::set_type_compound_operator(body[3].as_ref())
            .is_some()
        || !is_register_value(key.as_ref(), store.register.number)
        || !is_register_value(assignment_value.as_ref(), store.register.number)
        || !drains_enumeration
    {
        return false;
    }
    let Some(usage) = state.get_register_usage() else {
        return false;
    };
    let Some(store_src) = store.get_src() else {
        return false;
    };
    let Some(reads) = usage.get_reads(store_src.as_ref()) else {
        return false;
    };
    if reads.len() != 2 {
        return false;
    }
    let matches_read = |read_pos: &crate::graph::graph_source_item_pos::GraphSourceItemPos| {
        let item_matches = |target: &dyn GraphTargetItem| {
            target
                .get_src()
                .is_some_and(|src| src.get_address() == read_pos.item.get_address())
                && target.get_pos() == read_pos.pos
        };
        item_matches(key.as_ref()) || item_matches(assignment_value.as_ref())
    };
    if !reads.iter().all(matches_read) {
        return false;
    }
    let object = enumerate_object_at(list, index)
        .unwrap_or_else(|| Box::new(crate::graph::model::pop_item::PopItem::fresh_for_stack()));
    let mut commands: Vec<Box<dyn GraphTargetItem>> =
        body[4..].iter().map(|item| item.clone_box()).collect();
    let mut assignment_box = body[3].clone_box();
    super::super::model::set_type_action_item::set_type_set_value(
        assignment_box.as_mut(),
        null_direct_value(),
    );
    let loop_ref = loop_item.loop_ref().clone();
    for remove_at in [index + 1, index, index - 1] {
        if remove_at < list.len() {
            list.remove(remove_at);
        }
    }
    list.insert(
        index - 1,
        Box::new(ForInActionItem::new(
            None,
            None,
            loop_ref,
            assignment_box,
            object,
            std::mem::take(&mut commands),
        )),
    );
    true
}
