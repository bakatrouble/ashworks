// SPDX-License-Identifier: LGPL-3.0-or-later
//! Unpopped-push promotion of `Graph` (split of
//! `Graph.java`): `promoteUnpoppedPushItems`.
//! (`removeUnreadSetTemporaries` and
//! `resolvePopsAfterExitIfs` moved to the IR in
//! FLEX-282, `ir::final_passes` / `ir::resolve_pops`.)

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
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
        for item in list.iter_mut() {
            mark_unpopped_pushes(item);
        }
    }
}

/// Whether the list contains unresolved pops anywhere
/// (Java `containsPopItems`).
fn mark_unpopped_pushes(item: &mut Box<dyn GraphTargetItem>) {
    if let Some(push) = item.as_any_mut().downcast_mut::<PushItem>() {
        push.as_comment = true;
        push.comment = Some("unpopped".to_string());
    }
    if let Some(ifi) = item.as_any_mut().downcast_mut::<IfItem>() {
        mark_unpopped_pushes(&mut ifi.expression);
        for child in &mut ifi.on_true {
            mark_unpopped_pushes(child);
        }
        for child in &mut ifi.on_false {
            mark_unpopped_pushes(child);
        }
        return;
    }
    if is_block_item(item.as_ref())
        && let Some(subs) = block_subs_mut(item)
    {
        for sub in subs {
            for child in sub {
                mark_unpopped_pushes(child);
            }
        }
        return;
    }
    if let Some(rc) = item.base_mut().value.take() {
        let mut boxed = rc.clone_box();
        mark_unpopped_pushes(&mut boxed);
        item.base_mut().value = Some(std::rc::Rc::from(boxed));
    }
}
