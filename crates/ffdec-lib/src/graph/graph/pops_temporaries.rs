// SPDX-License-Identifier: LGPL-3.0-or-later
//! Unpopped-push promotion of `Graph` (split of
//! `Graph.java`): `promoteUnpoppedPushItems`.
//! (`removeUnreadSetTemporaries` and
//! `resolvePopsAfterExitIfs` moved to the IR in
//! , `ir::final_passes` / `ir::resolve_pops`.)

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, current_arena, ids_from_boxes, ids_to_boxes};
use crate::graph::model::if_item::IfItem;
use crate::graph::model::push_item::PushItem;

impl Graph {
    /// Marks unpopped pushes as comments (Java
    /// `promoteUnpoppedPushItemsToCommands`).
    pub fn promote_unpopped_push_items_to_commands(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        if self.has_shared_operand_stack() || Self::contains_pop_items(list) {
            return;
        }
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let ids = ids_from_boxes(std::mem::take(list));
        for id in &ids {
            Self::mark_unpopped_pushes_ids(*id);
        }
        *list = ids_to_boxes(&ids);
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
            Self::mark_unpopped_pushes_ids(expr_id);
            for child in &on_true {
                Self::mark_unpopped_pushes_ids(*child);
            }
            for child in &on_false {
                Self::mark_unpopped_pushes_ids(*child);
            }
            let mut arena = arena.borrow_mut();
            if let Some(ifi) = arena.get_mut(id).as_any_mut().downcast_mut::<IfItem>() {
                ifi.on_true = on_true;
                ifi.on_false = on_false;
            }
            return;
        }
        if is_block_item(arena.borrow().get(id)) {
            let sub_lists: Vec<Vec<ItemId>> = {
                let mut arena = arena.borrow_mut();
                block_subs_mut(arena.get_mut(id)).map_or_else(Vec::new, |subs| {
                    subs.iter().map(|s| (**s).clone()).collect()
                })
            };
            for sub in sub_lists {
                for child in sub {
                    Self::mark_unpopped_pushes_ids(child);
                }
            }
            return;
        }
        let value_rc = arena.borrow().get(id).base().value;
        if let Some(rc_id) = value_rc {
            let mut boxed = crate::graph::item_arena::clone_id(rc_id);
            Self::mark_unpopped_pushes_box(&mut boxed);
            let mut arena = arena.borrow_mut();
            arena.get_mut(id).base_mut().value = Some(arena.alloc(boxed));
        }
    }

    fn mark_unpopped_pushes_box(item: &mut Box<dyn GraphTargetItem>) {
        if let Some(push) = item.as_any_mut().downcast_mut::<PushItem>() {
            push.as_comment = true;
            push.comment = Some("unpopped".to_string());
        }
        if let Some(ifi) = item.as_any_mut().downcast_mut::<IfItem>() {
            let expr_id = ifi.expression;
            let on_true = std::mem::take(&mut ifi.on_true);
            let on_false = std::mem::take(&mut ifi.on_false);
            Self::mark_unpopped_pushes_ids(expr_id);
            for child in &on_true {
                Self::mark_unpopped_pushes_ids(*child);
            }
            for child in &on_false {
                Self::mark_unpopped_pushes_ids(*child);
            }
            ifi.on_true = on_true;
            ifi.on_false = on_false;
            return;
        }
        if is_block_item(item.as_ref()) {
            let sub_lists: Vec<Vec<ItemId>> = block_subs_mut(&mut **item)
                .map_or_else(Vec::new, |subs| {
                    subs.iter().map(|s| (**s).clone()).collect()
                });
            for sub in sub_lists {
                for child in sub {
                    Self::mark_unpopped_pushes_ids(child);
                }
            }
            return;
        }
        if let Some(rc_id) = item.base_mut().value.take() {
            let mut boxed = crate::graph::item_arena::clone_id(rc_id);
            Self::mark_unpopped_pushes_box(&mut boxed);
            item.base_mut().value = Some(crate::graph::item_arena::alloc_current(boxed));
        }
    }
}
