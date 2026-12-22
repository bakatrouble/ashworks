// SPDX-License-Identifier: LGPL-3.0-or-later
//! Late phases of `process_one_if` (split of
//! `process_one_if.rs` for the layout limit): invert /
//! break swaps and duplicated-tail pops.

use crate::graph::item_arena::ItemId;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::script_end_item::ScriptEndItem;

use super::process_ifs::{
    break_loop_id, continue_loop_id, is_break_or_exit, is_exit_or_continue_or_break,
};

pub(super) fn phase_invert_swap(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // Prefer continue/return/throw/break in onTrue.
    let invert_swap = {
        let arena = arena.borrow();
        let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
            return false;
        };
        !ifi.on_false.is_empty()
            && is_exit_or_continue_or_break(*crate::helpers::expect_last(&ifi.on_false))
            && arena
                .get(*crate::helpers::expect_last(&ifi.on_false))
                .as_any()
                .downcast_ref::<ScriptEndItem>()
                .is_none()
            && (ifi.on_true.is_empty()
                || !is_exit_or_continue_or_break(*crate::helpers::expect_last(&ifi.on_true)))
    };
    if invert_swap {
        let inverted_id = {
            let expr_id = arena
                .borrow()
                .get(ifi_id)
                .as_any()
                .downcast_ref::<IfItem>()
                .map(|ifi| ifi.expression);
            match expr_id {
                Some(expr_id) => {
                    let expr_rc = arena.borrow().get_rc(expr_id);

                    expr_rc.invert(None, expr_id)
                }
                None => return false,
            }
        };
        let old_on_true = {
            let mut arena = arena.borrow_mut();
            let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() else {
                return false;
            };
            ifi.expression = inverted_id;
            let old_on_true = std::mem::take(&mut ifi.on_true);
            ifi.on_true = std::mem::take(&mut ifi.on_false);
            old_on_true
        };
        for (offset, item) in old_on_true.into_iter().enumerate() {
            list.insert(i + offset, item);
        }
    }
    true
}

pub(super) fn phase_break_swap(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // Next item is break, onFalse empty, onTrue ends continue.
    // Java guards `!onTrue.isEmpty()` before indexing its
    // last item (Graph.java:3550-3551); an earlier phase may
    // have popped onTrue's only continue.
    let next_is_break = i < list.len()
        && arena
            .borrow()
            .get(list[i])
            .as_any()
            .downcast_ref::<BreakItem>()
            .is_some();
    if next_is_break {
        let should_swap = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return false;
            };
            ifi.on_false.is_empty()
                && !ifi.on_true.is_empty()
                && continue_loop_id(*crate::helpers::expect_last(&ifi.on_true)).is_some()
        };
        if should_swap {
            let inverted_id = {
                let expr_id = arena
                    .borrow()
                    .get(ifi_id)
                    .as_any()
                    .downcast_ref::<IfItem>()
                    .map(|ifi| ifi.expression);
                match expr_id {
                    Some(expr_id) => {
                        let expr_rc = arena.borrow().get_rc(expr_id);

                        expr_rc.invert(None, expr_id)
                    }
                    None => return false,
                }
            };
            let old_on_true = {
                let mut arena = arena.borrow_mut();
                let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() else {
                    return false;
                };
                ifi.expression = inverted_id;
                std::mem::take(&mut ifi.on_true)
            };
            for (offset, item) in old_on_true.into_iter().enumerate() {
                list.insert(i + 1 + offset, item);
            }
            let break_item = list.remove(i);
            let mut arena = arena.borrow_mut();
            if let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() {
                ifi.on_true.push(break_item);
            }
        }
    }
    true
}

pub(super) fn phase_last_break_swap(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // Last item exit/break, onFalse empty, onTrue ends
    // continue: swap branches and move following items in.
    let last_is_break_exit = list.last().is_some_and(|last| is_break_or_exit(*last));
    if last_is_break_exit {
        let should_swap = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return false;
            };
            ifi.on_false.is_empty()
                && !ifi.on_true.is_empty()
                && arena
                    .get(*crate::helpers::expect_last(&ifi.on_true))
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .is_some()
        };
        if should_swap {
            let mut on_true_items: Vec<ItemId> = list.drain(i..).collect();
            let inverted_id = {
                let expr_id = arena
                    .borrow()
                    .get(ifi_id)
                    .as_any()
                    .downcast_ref::<IfItem>()
                    .map(|ifi| ifi.expression);
                match expr_id {
                    Some(expr_id) => {
                        let expr_rc = arena.borrow().get_rc(expr_id);

                        expr_rc.invert(None, expr_id)
                    }
                    None => return false,
                }
            };
            let old_on_true = {
                let mut arena = arena.borrow_mut();
                let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() else {
                    return false;
                };
                ifi.expression = inverted_id;
                std::mem::take(&mut ifi.on_true)
            };
            for (offset, item) in old_on_true.into_iter().enumerate() {
                list.insert(i + offset, item);
            }
            let mut arena = arena.borrow_mut();
            if let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() {
                ifi.on_true.append(&mut on_true_items);
            }
        }
    }
    true
}

pub(super) fn phase_pop_duplicated(
    arena: &std::rc::Rc<std::cell::RefCell<crate::graph::item_arena::ItemArena>>,
    ifi_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
) -> bool {
    // Duplicated continue/break right after the if.
    if i < list.len() {
        let pops = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return false;
            };
            if ifi.on_false.is_empty() && !ifi.on_true.is_empty() {
                let next_cont = arena
                    .get(list[i])
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .map(|c| c.loop_id);
                let next_break = arena
                    .get(list[i])
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .map(|b| b.loop_id);
                let mut n = 0;
                let mut pos = ifi.on_true.len();
                if next_cont.is_some() && continue_loop_id(ifi.on_true[pos - 1]) == next_cont {
                    n += 1;
                    pos -= 1;
                }
                // Java re-reads onTrue's last here (would throw if the
                // pop emptied it); guarded in Rust.
                if pos > 0
                    && next_break.is_some()
                    && break_loop_id(ifi.on_true[pos - 1]) == next_break
                {
                    n += 1;
                }
                n
            } else {
                0
            }
        };
        if pops > 0 {
            let mut arena = arena.borrow_mut();
            if let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() {
                for _ in 0..pops {
                    ifi.on_true.pop();
                }
            }
        }
    }
    true
}
