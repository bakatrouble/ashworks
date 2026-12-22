// SPDX-License-Identifier: LGPL-3.0-or-later
//! Unpopped-push promotion of `Graph` (split of
//! `Graph.java`): `promoteUnpoppedPushItems`.
//! (`removeUnreadSetTemporaries` and
//! `resolvePopsAfterExitIfs` moved to the IR in
//! , `ir::final_passes` / `ir::resolve_pops`.)

use super::hooks_dispatch::has_shared_operand_stack;
use super::search_helpers::contains_pop_items;
use crate::graph::block::{is_block_item, with_block_subs_mut};
use crate::graph::graph::GraphContext;
use crate::graph::item_arena::ensure_unit;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::if_item::IfItem;
use crate::graph::model::push_item::PushItem;

pub fn promote_unpopped_push_items_to_commands(graph: &mut GraphContext, list: &mut [ItemId]) {
    if has_shared_operand_stack(graph) || contains_pop_items(list) {
        return;
    }
    let (_unit, _unit_guard) = ensure_unit();
    for &id in list.iter() {
        mark_unpopped_pushes_ids(id);
    }
}

fn mark_unpopped_pushes_ids(id: ItemId) {
    let Some(arena) = current_arena() else {
        return;
    };
    {
        let mut arena = arena.borrow_mut();
        if let Some(push) = arena.get_mut(id).as_any_mut().downcast_mut::<PushItem>() {
            push.as_comment = true;
            push.comment = Some("unpopped".to_string());
        }
    }
    let if_taken: Option<(ItemId, Vec<ItemId>, Vec<ItemId>)> = {
        let mut arena = arena.borrow_mut();
        arena
            .get_mut(id)
            .as_any_mut()
            .downcast_mut::<IfItem>()
            .map(|ifi| {
                (
                    ifi.expression,
                    std::mem::take(&mut ifi.on_true),
                    std::mem::take(&mut ifi.on_false),
                )
            })
    };
    if let Some((expr_id, on_true, on_false)) = if_taken {
        mark_unpopped_pushes_ids(expr_id);
        for child in &on_true {
            mark_unpopped_pushes_ids(*child);
        }
        for child in &on_false {
            mark_unpopped_pushes_ids(*child);
        }
        let mut arena = arena.borrow_mut();
        if let Some(ifi) = arena.get_mut(id).as_any_mut().downcast_mut::<IfItem>() {
            ifi.on_true = on_true;
            ifi.on_false = on_false;
        }
        return;
    }
    if is_block_item(id) {
        let sub_lists: Vec<Vec<ItemId>> = {
            let mut arena = arena.borrow_mut();
            with_block_subs_mut(arena.get_mut(id), |subs| {
                subs.iter().map(|s| (**s).clone()).collect()
            })
            .unwrap_or_default()
        };
        for sub in sub_lists {
            for child in sub {
                mark_unpopped_pushes_ids(child);
            }
        }
        return;
    }
    let value_rc = arena.borrow().get(id).base().value;
    if let Some(rc_id) = value_rc {
        mark_unpopped_pushes_ids(rc_id);
    }
}
