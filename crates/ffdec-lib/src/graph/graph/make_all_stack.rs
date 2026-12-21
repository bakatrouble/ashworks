// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Graph.makeAllStack` (split from `graph/mod.rs`
//! for the layout limit).

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Moves trailing push items to the stack (Java static
    /// `makeAllStack`). Java pushes each push's raw `value`;
    /// here the value is cloned (owned boxes cannot move out of
    /// the removed item while it is a trait object).
    pub fn make_all_stack(
        commands: &mut Vec<crate::graph::item_arena::ItemId>,
        stack: &mut TranslateStack,
    ) {
        let mut pcnt = 0;
        for command in commands.iter().rev() {
            let is_push = crate::graph::item_arena::current_arena().is_some_and(|arena| {
                arena
                    .borrow()
                    .get(*command)
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .is_some()
            });
            if is_push {
                pcnt += 1;
            } else {
                break;
            }
        }
        let split_at = commands.len() - pcnt;
        let trailing: Vec<crate::graph::item_arena::ItemId> = commands.drain(split_at..).collect();
        for id in trailing {
            let value_box = crate::graph::item_arena::current_arena().and_then(|arena| {
                let arena = arena.borrow();
                arena
                    .get(id)
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(|push| push.value())
                    .map(GraphTargetItem::clone_box)
            });
            if let Some(value) = value_box {
                stack.push(value);
            }
        }
    }
}
