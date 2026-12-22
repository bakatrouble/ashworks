// SPDX-License-Identifier: LGPL-3.0-or-later
//! Item-search helpers of `Graph` (split of `Graph.java`):
//! unresolved-pop / stack-operation scans and the
//! continues-command search. See `print_helpers.rs` for the
//! module-level porting notes.

use crate::graph::block::{block_subs_ref, is_block_item, with_block_subs_mut};
use crate::graph::graph::Graph;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::ir::{ExprKind, ExprRef, Stmt};

/// Visitor adapter recording the first matching item (Java
/// anonymous `AbstractGraphTargetVisitor` searches).
struct SearchFlag<'a, F: Fn(crate::graph::item_arena::ItemId) -> bool> {
    found: &'a mut bool,
    pred: F,
}

impl<F: Fn(crate::graph::item_arena::ItemId) -> bool> GraphTargetVisitorInterface
    for SearchFlag<'_, F>
{
    fn visit(&mut self, item: crate::graph::item_arena::ItemId) -> bool {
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
    pub fn contains_pop_items(list: &[crate::graph::item_arena::ItemId]) -> bool {
        Self::contains_pop_id(list.iter().copied())
    }

    /// `contains_pop_items` over IR storage nodes (storage flip).
    #[must_use]
    pub fn contains_pop_items_nodes(list: &[crate::ir::node::Node]) -> bool {
        list.iter()
            .any(|node| Self::contains_pop_items(&[node.id()]))
    }

    fn contains_pop_id(items: impl Iterator<Item = crate::graph::item_arena::ItemId>) -> bool {
        fn is_unresolved_pop(item: crate::graph::item_arena::ItemId) -> bool {
            crate::graph::item_arena::with_item(item, |item| {
                item.as_any()
                    .downcast_ref::<PopItem>()
                    .is_some_and(|pop| pop.resolved_value.is_none())
            })
            .unwrap_or_default()
        }
        for item in items {
            if is_unresolved_pop(item) {
                return true;
            }
            let mut found = false;
            let item_rc = crate::graph::unit_arena::must_rc(item);
            crate::graph::graph_target_item::helpers::visit_recursively(
                &**item_rc,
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
    pub fn contains_stack_operations(expression: crate::graph::item_arena::ItemId) -> bool {
        fn is_stack_op(item: crate::graph::item_arena::ItemId) -> bool {
            crate::graph::item_arena::with_item(item, |item| {
                item.as_any().downcast_ref::<PushItem>().is_some()
                    // BranchStackResistant: no ported implementors yet.
                    || item
                        .as_any()
                        .downcast_ref::<PopItem>()
                        .is_some_and(|pop| pop.resolved_value.is_none())
            })
            .unwrap_or_default()
        }
        if is_stack_op(expression) {
            return true;
        }
        let mut found = false;
        let expression_rc = crate::graph::unit_arena::must_rc(expression);
        crate::graph::graph_target_item::helpers::visit_recursively(
            &**expression_rc,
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
    pub fn item_tree_contains_push(item: crate::graph::item_arena::ItemId) -> bool {
        fn is_push(candidate: crate::graph::item_arena::ItemId) -> bool {
            crate::graph::item_arena::with_item(candidate, |item| {
                item.as_any().downcast_ref::<PushItem>().is_some()
            })
            .unwrap_or_default()
        }
        if is_push(item) {
            return true;
        }
        let mut found = false;
        let item_rc = crate::graph::unit_arena::must_rc(item);
        crate::graph::graph_target_item::helpers::visit_recursively(
            &**item_rc,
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
    pub fn count_continues_commands(
        commands: &[crate::graph::item_arena::ItemId],
        loop_id: i64,
    ) -> usize {
        let Some(arena) = crate::graph::item_arena::current_arena() else {
            return 0;
        };
        let mut count = 0;
        for id in commands {
            let arena_ref = arena.borrow();
            let item = arena_ref.get(*id);
            if let Some(cont) = item.as_any().downcast_ref::<ContinueItem>()
                && cont.loop_id == loop_id
            {
                count += 1;
            }
            if is_block_item(*id)
                && let Some(subs) = block_subs_ref(*id)
            {
                // Recurse through reference subs (read-only count;
                // Java `Block.getSubs()` is a live view).
                for sub in &subs {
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
        commands: &mut Vec<crate::graph::item_arena::ItemId>,
        loop_id: i64,
        items: Vec<crate::graph::item_arena::ItemId>,
    ) -> bool {
        let Some(arena) = crate::graph::item_arena::current_arena() else {
            return false;
        };
        for idx in 0..commands.len() {
            let id = commands[idx];
            let is_continue = arena
                .borrow()
                .get(id)
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some_and(|cont| cont.loop_id == loop_id);
            if is_continue {
                let at = commands.len() - 1;
                for (offset, new_item) in items.into_iter().enumerate() {
                    commands.insert(at + offset, new_item);
                }
                return true;
            }
            if is_block_item(id) {
                let mut sub_lists: Vec<Vec<crate::graph::item_arena::ItemId>> = {
                    let mut arena = arena.borrow_mut();
                    with_block_subs_mut(arena.get_mut(id), |subs| {
                        subs.iter().map(|s| (**s).clone()).collect()
                    })
                    .unwrap_or_default()
                };
                let mut inserted = false;
                for sub in &mut sub_lists {
                    if Self::insert_into_first_continue_list(sub, loop_id, items.clone()) {
                        inserted = true;
                        break;
                    }
                }
                if !sub_lists.is_empty() {
                    let mut arena = arena.borrow_mut();
                    with_block_subs_mut(arena.get_mut(id), |subs| {
                        for (dst, src) in subs.iter_mut().zip(sub_lists) {
                            **dst = src;
                        }
                    });
                }
                if inserted {
                    return true;
                }
            }
        }
        false
    }

    /// `contains_pop_items` over IR statements (step-7
    /// flip): unresolved pop anywhere in the statement
    /// or expression subtrees (memoized descent, as in
    /// `ir::resolve_pops`).
    #[must_use]
    pub fn contains_pop_items_stmt(list: &[Stmt]) -> bool {
        fn expr_has_pop(expr: &ExprRef, seen: &mut std::collections::HashSet<usize>) -> bool {
            let ptr = std::rc::Rc::as_ptr(expr).cast::<()>() as usize;
            if !seen.insert(ptr) {
                return false;
            }
            if matches!(expr.kind, ExprKind::Pop(None, _)) {
                return true;
            }
            crate::ir::query::children(expr)
                .into_iter()
                .any(|child| expr_has_pop(&child, seen))
        }
        fn list_has_pop(list: &[Stmt], seen: &mut std::collections::HashSet<usize>) -> bool {
            list.iter().any(|stmt| {
                matches!(stmt, Stmt::Pop(None, _))
                    || stmt
                        .direct_exprs()
                        .iter()
                        .any(|expr| expr_has_pop(expr, seen))
                    || stmt.subs().iter().any(|sub| list_has_pop(sub, seen))
            })
        }
        list_has_pop(list, &mut std::collections::HashSet::new())
    }

    /// `count_continues_commands` over IR statements.
    #[must_use]
    pub fn count_continues_commands_stmt(commands: &[Stmt], loop_id: i64) -> usize {
        let mut count = 0;
        for item in commands {
            if matches!(item, Stmt::Continue { loop_id: id, .. } if *id == loop_id) {
                count += 1;
            }
            for sub in item.subs() {
                count += Self::count_continues_commands_stmt(sub, loop_id);
            }
        }
        count
    }

    /// `insert_into_first_continue_list` over IR
    /// statements.
    pub fn insert_into_first_continue_list_stmt(
        commands: &mut Vec<Stmt>,
        loop_id: i64,
        items: Vec<Stmt>,
    ) -> bool {
        for index in 0..commands.len() {
            if matches!(&commands[index], Stmt::Continue { loop_id: id, .. } if *id == loop_id) {
                let at = commands.len() - 1;
                for (offset, new_item) in items.into_iter().enumerate() {
                    commands.insert(at + offset, new_item);
                }
                return true;
            }
            for sub in commands[index].subs_mut() {
                if Self::insert_into_first_continue_list_stmt(sub, loop_id, items.clone()) {
                    return true;
                }
            }
        }
        false
    }
}
