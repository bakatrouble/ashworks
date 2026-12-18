// SPDX-License-Identifier: LGPL-3.0-or-later
//! Item-search helpers of `Graph` (split of `Graph.java`):
//! unresolved-pop / stack-operation scans and the
//! continues-command search. See `print_helpers.rs` for the
//! module-level porting notes.

use crate::graph::block::{block_subs_mut, block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;

/// Visitor adapter recording the first matching item (Java
/// anonymous `AbstractGraphTargetVisitor` searches).
struct SearchFlag<'a, F: Fn(&dyn GraphTargetItem) -> bool> {
    found: &'a mut bool,
    pred: F,
}

impl<F: Fn(&dyn GraphTargetItem) -> bool> GraphTargetVisitorInterface for SearchFlag<'_, F> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        if (self.pred)(item) {
            *self.found = true;
            false
        } else {
            true
        }
    }
}

impl Graph {
    /// Whether any item (recursively) is an unresolved pop
    /// (Java `containsPopItems`).
    #[must_use]
    pub fn contains_pop_items(list: &[Box<dyn GraphTargetItem>]) -> bool {
        Self::contains_pop_dyn(list.iter().map(|item| &**item))
    }

    /// `contains_pop_items` over IR storage nodes (storage flip).
    #[must_use]
    pub fn contains_pop_items_nodes(list: &[crate::ir::node::Node]) -> bool {
        Self::contains_pop_dyn(list.iter().map(|item| &**item))
    }

    fn contains_pop_dyn<'a>(items: impl Iterator<Item = &'a dyn GraphTargetItem>) -> bool {
        fn is_unresolved_pop(item: &dyn GraphTargetItem) -> bool {
            item.as_any()
                .downcast_ref::<PopItem>()
                .is_some_and(|pop| pop.resolved_value.is_none())
        }
        for item in items {
            if is_unresolved_pop(item) {
                return true;
            }
            let mut found = false;
            crate::graph::graph_target_item::helpers::visit_recursively(
                item,
                &mut SearchFlag {
                    found: &mut found,
                    pred: is_unresolved_pop,
                },
            );
            if found {
                return true;
            }
        }
        false
    }

    /// Whether the expression (recursively) contains stack
    /// operations (Java `containsStackOperations`).
    #[must_use]
    pub fn contains_stack_operations(expression: &dyn GraphTargetItem) -> bool {
        fn is_stack_op(item: &dyn GraphTargetItem) -> bool {
            item.as_any().downcast_ref::<PushItem>().is_some()
                // BranchStackResistant: no ported implementors yet.
                || item
                    .as_any()
                    .downcast_ref::<PopItem>()
                    .is_some_and(|pop| pop.resolved_value.is_none())
        }
        if is_stack_op(expression) {
            return true;
        }
        let mut found = false;
        crate::graph::graph_target_item::helpers::visit_recursively(
            expression,
            &mut SearchFlag {
                found: &mut found,
                pred: is_stack_op,
            },
        );
        found
    }

    /// Whether `item` or any descendant is a push (Java
    /// `getAllSubItemsRecursively` push scan, ref walk).
    #[must_use]
    pub fn item_tree_contains_push(item: &dyn GraphTargetItem) -> bool {
        fn is_push(candidate: &dyn GraphTargetItem) -> bool {
            candidate.as_any().downcast_ref::<PushItem>().is_some()
        }
        if is_push(item) {
            return true;
        }
        let mut found = false;
        crate::graph::graph_target_item::helpers::visit_recursively(
            item,
            &mut SearchFlag {
                found: &mut found,
                pred: is_push,
            },
        );
        found
    }

    /// Number of command lists containing a direct continue for
    /// `loop_id` (Java `getContinuesCommands` result size; Java
    /// adds the list once per matching direct continue).
    #[must_use]
    pub fn count_continues_commands(commands: &[Box<dyn GraphTargetItem>], loop_id: i64) -> usize {
        let mut count = 0;
        for item in commands {
            if let Some(cont) = item.as_any().downcast_ref::<ContinueItem>()
                && cont.loop_id == loop_id
            {
                count += 1;
            }
            if is_block_item(item.as_ref())
                && let Some(subs) = block_subs_ref(item.as_ref())
            {
                // Recurse through reference subs (read-only count;
                // Java `Block.getSubs()` is a live view, FLEX-248).
                for sub in subs {
                    count += Self::count_continues_commands(sub, loop_id);
                }
            }
        }
        count
    }

    /// Inserts `items` before the last element of the first
    /// command list (Java traversal order) containing a direct
    /// continue for `loop_id` (Java `getContinuesCommands`
    /// consumer in `handleLoop`). Returns whether found.
    pub fn insert_into_first_continue_list(
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        loop_id: i64,
        items: Vec<Box<dyn GraphTargetItem>>,
    ) -> bool {
        for item in commands.iter_mut() {
            if let Some(cont) = item.as_any().downcast_ref::<ContinueItem>()
                && cont.loop_id == loop_id
            {
                let at = commands.len() - 1;
                for (offset, new_item) in items.into_iter().enumerate() {
                    commands.insert(at + offset, new_item);
                }
                return true;
            }
            if is_block_item(item.as_ref())
                && let Some(subs) = block_subs_mut(item)
            {
                for sub in subs {
                    if Self::insert_into_first_continue_list(
                        sub,
                        loop_id,
                        items.iter().map(|i| i.clone_box()).collect(),
                    ) {
                        return true;
                    }
                }
            }
        }
        false
    }
}
