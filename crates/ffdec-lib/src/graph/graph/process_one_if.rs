// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-if processing of `processIfs` (split of
//! `graph/graph/process_ifs.rs`).

use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::if_item::IfItem;

use super::process_ifs::{continue_loop_id, is_break_or_exit, is_exit_or_continue_or_break};

fn phase_hoist_false_continue(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // Helper: last item of a branch list as arena item id.
    // Both branches end with continue of the same loop:
    // hoist onFalse's continue after the if.
    let branch_lasts_match = {
        let (on_true_empty, on_false_empty, true_last, false_last) = {
            let arena = arena.borrow();
            let ifi = arena.get(ifi_id).as_any().downcast_ref::<IfItem>();
            match ifi {
                Some(ifi) => (
                    ifi.on_true.is_empty(),
                    ifi.on_false.is_empty(),
                    ifi.on_true.last().copied(),
                    ifi.on_false.last().copied(),
                ),
                None => (true, true, None, None),
            }
        };
        !on_true_empty
            && !on_false_empty
            && match (true_last, false_last) {
                (Some(t), Some(f)) => {
                    let _arena = arena.borrow();
                    continue_loop_id(t) == continue_loop_id(f) && continue_loop_id(t).is_some()
                }
                _ => false,
            }
    };
    if branch_lasts_match {
        let moved = {
            let mut arena = arena.borrow_mut();
            arena
                .get_mut(ifi_id)
                .as_any_mut()
                .downcast_mut::<IfItem>()
                .map(|ifi| ifi.on_false.remove(ifi.on_false.len() - 1))
        };
        if let Some(moved) = moved {
            list.insert(i, moved);
        }
    }
    true
}

fn phase_drop_next_continue(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // Next item is continue and onTrue ends with the same
    // continue (onFalse empty): drop the in-branch one.
    let next_continue = if i < list.len() {
        let arena = arena.borrow();
        arena
            .get(list[i])
            .as_any()
            .downcast_ref::<ContinueItem>()
            .map(|c| c.loop_id)
    } else {
        None
    };
    if let Some(next_id) = next_continue {
        let should_pop = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return false;
            };
            ifi.on_false.is_empty()
                && !ifi.on_true.is_empty()
                && continue_loop_id(*crate::helpers::expect_last(&ifi.on_true)) == Some(next_id)
        };
        if should_pop {
            let mut arena = arena.borrow_mut();
            if let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() {
                ifi.on_true.pop();
            }
        }
    }
    true
}

fn phase_hoist_true_continue(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // onFalse ends exit/break and onTrue ends continue:
    // hoist the continue after the if.
    let hoist_true_continue = {
        let arena = arena.borrow();
        let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
            return false;
        };
        !ifi.on_true.is_empty()
            && !ifi.on_false.is_empty()
            && is_break_or_exit(*crate::helpers::expect_last(&ifi.on_false))
            && arena
                .get(*crate::helpers::expect_last(&ifi.on_true))
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some()
    };
    if hoist_true_continue {
        let moved = {
            let mut arena = arena.borrow_mut();
            arena
                .get_mut(ifi_id)
                .as_any_mut()
                .downcast_mut::<IfItem>()
                .map(|ifi| ifi.on_true.remove(ifi.on_true.len() - 1))
        };
        if let Some(moved) = moved {
            list.insert(i, moved);
        }
    }
    true
}

fn phase_move_false_after(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // onTrue ends exit/continue/break: move onFalse after.
    let move_false_after = {
        let arena = arena.borrow();
        let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
            return false;
        };
        !ifi.on_true.is_empty()
            && !ifi.on_false.is_empty()
            && is_exit_or_continue_or_break(*crate::helpers::expect_last(&ifi.on_true))
    };
    if move_false_after {
        let on_false_items = {
            let mut arena = arena.borrow_mut();
            arena
                .get_mut(ifi_id)
                .as_any_mut()
                .downcast_mut::<IfItem>()
                .map_or_else(Vec::new, |ifi| std::mem::take(&mut ifi.on_false))
        };
        for (offset, item) in on_false_items.into_iter().enumerate() {
            list.insert(i + offset, item);
        }
    }
    true
}

pub(super) fn process_one_if(ifi_id: ItemId, list: &mut Vec<ItemId>, i: usize) {
    let Some(arena) = current_arena() else {
        return;
    };
    if !phase_hoist_false_continue(&arena, ifi_id, list, i) {
        return;
    }
    if !phase_drop_next_continue(&arena, ifi_id, list, i) {
        return;
    }
    if !phase_hoist_true_continue(&arena, ifi_id, list, i) {
        return;
    }
    if !phase_move_false_after(&arena, ifi_id, list, i) {
        return;
    }
    if !super::process_one_if_late::phase_invert_swap(&arena, ifi_id, list, i) {
        return;
    }
    if !super::process_one_if_late::phase_break_swap(&arena, ifi_id, list, i) {
        return;
    }
    if !super::process_one_if_late::phase_last_break_swap(&arena, ifi_id, list, i) {
        return;
    }
    if !super::process_one_if_late::phase_pop_duplicated(&arena, ifi_id, list, i) {}
}
