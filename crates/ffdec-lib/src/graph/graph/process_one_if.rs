// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-if processing of `processIfs` (split of
//! `graph/graph/process_ifs.rs`).

use crate::graph::graph::Graph;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::script_end_item::ScriptEndItem;

use super::process_ifs::{
    break_loop_id, continue_loop_id, is_break_or_exit, is_exit_or_continue_or_break,
};

impl Graph {
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "Java processIfs per-if phases kept sequential; branch lengths checked just above"
    )]
    pub(super) fn process_one_if(ifi_id: ItemId, list: &mut Vec<ItemId>, i: usize) {
        let Some(arena) = current_arena() else {
            return;
        };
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
                        let arena = arena.borrow();
                        continue_loop_id(arena.get(t)) == continue_loop_id(arena.get(f))
                            && continue_loop_id(arena.get(t)).is_some()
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
                    return;
                };
                ifi.on_false.is_empty()
                    && !ifi.on_true.is_empty()
                    && continue_loop_id(arena.get(*ifi.on_true.last().expect("checked")))
                        == Some(next_id)
            };
            if should_pop {
                let mut arena = arena.borrow_mut();
                if let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() {
                    ifi.on_true.pop();
                }
            }
        }

        // onFalse ends exit/break and onTrue ends continue:
        // hoist the continue after the if.
        let hoist_true_continue = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return;
            };
            !ifi.on_true.is_empty()
                && !ifi.on_false.is_empty()
                && is_break_or_exit(arena.get(*ifi.on_false.last().expect("checked")))
                && arena
                    .get(*ifi.on_true.last().expect("checked"))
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

        // onTrue ends exit/continue/break: move onFalse after.
        let move_false_after = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return;
            };
            !ifi.on_true.is_empty()
                && !ifi.on_false.is_empty()
                && is_exit_or_continue_or_break(arena.get(*ifi.on_true.last().expect("checked")))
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

        // Prefer continue/return/throw/break in onTrue.
        let invert_swap = {
            let arena = arena.borrow();
            let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                return;
            };
            !ifi.on_false.is_empty()
                && is_exit_or_continue_or_break(arena.get(*ifi.on_false.last().expect("checked")))
                && arena
                    .get(*ifi.on_false.last().expect("checked"))
                    .as_any()
                    .downcast_ref::<ScriptEndItem>()
                    .is_none()
                && (ifi.on_true.is_empty()
                    || !is_exit_or_continue_or_break(
                        arena.get(*ifi.on_true.last().expect("checked")),
                    ))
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
                        let inverted = expr_rc.invert(None, expr_id);
                        let inverted_box = crate::graph::item_arena::clone_id(inverted);
                        arena.borrow_mut().alloc(inverted_box)
                    }
                    None => return,
                }
            };
            let old_on_true = {
                let mut arena = arena.borrow_mut();
                let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>() else {
                    return;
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
                    return;
                };
                ifi.on_false.is_empty()
                    && !ifi.on_true.is_empty()
                    && continue_loop_id(arena.get(*ifi.on_true.last().expect("checked"))).is_some()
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
                            let inverted = expr_rc.invert(None, expr_id);
                            let inverted_box = crate::graph::item_arena::clone_id(inverted);
                            arena.borrow_mut().alloc(inverted_box)
                        }
                        None => return,
                    }
                };
                let old_on_true = {
                    let mut arena = arena.borrow_mut();
                    let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>()
                    else {
                        return;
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

        // Last item exit/break, onFalse empty, onTrue ends
        // continue: swap branches and move following items in.
        let last_is_break_exit = list
            .last()
            .is_some_and(|last| is_break_or_exit(arena.borrow().get(*last)));
        if last_is_break_exit {
            let should_swap = {
                let arena = arena.borrow();
                let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                    return;
                };
                ifi.on_false.is_empty()
                    && !ifi.on_true.is_empty()
                    && arena
                        .get(*ifi.on_true.last().expect("checked"))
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
                            let inverted = expr_rc.invert(None, expr_id);
                            let inverted_box = crate::graph::item_arena::clone_id(inverted);
                            arena.borrow_mut().alloc(inverted_box)
                        }
                        None => return,
                    }
                };
                let old_on_true = {
                    let mut arena = arena.borrow_mut();
                    let Some(ifi) = arena.get_mut(ifi_id).as_any_mut().downcast_mut::<IfItem>()
                    else {
                        return;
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

        // Duplicated continue/break right after the if.
        if i < list.len() {
            let pops = {
                let arena = arena.borrow();
                let Some(ifi) = arena.get(ifi_id).as_any().downcast_ref::<IfItem>() else {
                    return;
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
                    if next_cont.is_some()
                        && continue_loop_id(arena.get(ifi.on_true[pos - 1])) == next_cont
                    {
                        n += 1;
                        pos -= 1;
                    }
                    // Java re-reads onTrue's last here (would throw if the
                    // pop emptied it); guarded in Rust.
                    if pos > 0
                        && next_break.is_some()
                        && break_loop_id(arena.get(ifi.on_true[pos - 1])) == next_break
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
    }
}
