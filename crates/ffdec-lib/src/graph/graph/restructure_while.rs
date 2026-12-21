// SPDX-License-Identifier: LGPL-3.0-or-later
//! While-true/outer-continue restructuring of `Graph`
//! (split of `Graph.java`): `restructureWhileTrueContinueOuter`,
//! `countBreaksOfLoop`, `insertBeforeBreaksOfLoop`.
//!
//! Java mutates live lists; here the while item's command
//! list is taken out, restructured, and put back.

use crate::graph::block::{block_subs_mut, block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, current_arena, ids_from_boxes, ids_to_boxes};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;

impl Graph {
    /// Restructures an inner `while (true)` whose condition is
    /// expressed by a continue of an outer loop (Java
    /// `restructureWhileTrueContinueOuter`).
    pub fn restructure_while_true_continue_outer(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(list));
        self.restructure_while_true_continue_outer_ids(&mut ids);
        *list = ids_to_boxes(&ids);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Java restructureWhileTrueContinueOuter phases kept sequential"
    )]
    fn restructure_while_true_continue_outer_ids(&mut self, list: &mut Vec<ItemId>) {
        let Some(arena) = current_arena() else {
            return;
        };
        let mut i = 0;
        while i < list.len() {
            let Some(mut plan) = Self::while_restructure_plan(list[i]) else {
                i += 1;
                continue;
            };
            let outer_loop_id = plan.outer_loop_id;
            let whi_loop_id = plan.whi_loop_id;
            if outer_loop_id == whi_loop_id {
                i += 1;
                continue;
            }
            // The while item must carry commands below; check
            // by reference first so the trailing split-off
            // cannot lose items on the skip paths.
            let has_commands = {
                let arena = arena.borrow();
                arena
                    .get(list[i])
                    .as_any()
                    .downcast_ref::<WhileItem>()
                    .and_then(|whi| whi.commands.as_ref())
                    .is_some()
            };
            if !has_commands {
                i += 1;
                continue;
            }
            // Trailing statements after the while (only on the
            // break path), minus trailing outer continues.
            // Moved out of the list (the list is truncated to
            // the while below, as in Java) instead of
            // deep-cloned: cloning the trailing list per
            // restructured while multiplied clone work on
            // nested-loop bodies (gdb-sampled clone storm in
            // `restructureWhileTrueContinueOuter`).
            let mut after: Vec<ItemId> = list.split_off(i + 1);
            while after.last().is_some_and(|last| {
                arena
                    .borrow()
                    .get(*last)
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .is_some_and(|cont| cont.loop_id == outer_loop_id)
            }) {
                after.pop();
            }

            // Mutate the while commands (taken out, restructured,
            // put back below with the new expression).
            let mut commands: Vec<ItemId> = {
                let mut arena = arena.borrow_mut();
                let Some(whi) = arena
                    .get_mut(list[i])
                    .as_any_mut()
                    .downcast_mut::<WhileItem>()
                else {
                    i += 1;
                    continue;
                };
                let Some(commands) = whi.commands.take() else {
                    i += 1;
                    continue;
                };
                commands
            };
            if plan.outer_continuation.is_some() {
                commands = plan.body_from_if.take().unwrap_or_default();
            } else {
                if !commands.is_empty() {
                    commands.remove(0);
                }
                if let Some(body_from_if) = plan.body_from_if.take() {
                    for (offset, item) in body_from_if.into_iter().enumerate() {
                        commands.insert(offset, item);
                    }
                }
            }
            Self::change_continue_to_break_ids(&mut commands, outer_loop_id, whi_loop_id, self);
            let break_count = Self::count_breaks_of_loop(&commands, whi_loop_id);
            if !after.is_empty() {
                if break_count == 1 {
                    Self::insert_before_breaks_of_loop(
                        &mut commands,
                        whi_loop_id,
                        &mut after,
                        false,
                    );
                } else if break_count > 1 {
                    Self::insert_before_breaks_of_loop(
                        &mut commands,
                        whi_loop_id,
                        &mut after,
                        true,
                    );
                }
                // break_count == 0: unreachable after — dropped (Java).
            }

            // New condition from the if expression.
            let expr_id = if plan.invert_cond {
                let expr_rc = arena.borrow().get_rc(plan.if_expression);
                let inverted = expr_rc.invert(None, plan.if_expression);
                let inverted_box = crate::graph::item_arena::clone_id(inverted);
                arena.borrow_mut().alloc(inverted_box)
            } else {
                plan.if_expression
            };
            {
                let mut arena = arena.borrow_mut();
                if let Some(whi) = arena
                    .get_mut(list[i])
                    .as_any_mut()
                    .downcast_mut::<WhileItem>()
                {
                    whi.commands = Some(commands);
                    whi.expression = Some(vec![expr_id]);
                }
            }

            list.truncate(i + 1);
            if let Some(outer_continuation) = plan.outer_continuation.take() {
                list.extend(outer_continuation);
            }
            i += 1;
        }
    }

    /// Extracts the restructure decision for a while item
    /// (Java inline phase of `restructureWhileTrueContinueOuter`).
    fn while_restructure_plan(item_id: ItemId) -> Option<WhileRestructurePlan> {
        let arena = current_arena()?;
        let arena = arena.borrow();
        let whi = arena.get(item_id).as_any().downcast_ref::<WhileItem>()?;
        let whi_loop_id = whi.loop_ref().borrow().id;
        let expression = whi.expression.as_ref()?;
        let last_expr = expression.last()?;
        arena.get(*last_expr).as_any().downcast_ref::<TrueItem>()?;
        let commands = whi.commands.as_ref()?;
        if commands.is_empty() {
            return None;
        }
        let ifi = arena.get(commands[0]).as_any().downcast_ref::<IfItem>()?;
        let mut outer_loop_id: Option<i64> = None;
        let mut invert_cond = false;
        let mut body_from_if: Option<Vec<ItemId>> = None;
        let mut outer_continuation: Option<Vec<ItemId>> = None;

        let single_continue = |branch: &[ItemId]| {
            if branch.len() == 1 {
                arena
                    .get(branch[0])
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .map(|cont| cont.loop_id)
            } else {
                None
            }
        };
        if ifi.on_false.is_empty()
            && let Some(id) = single_continue(&ifi.on_true)
        {
            outer_loop_id = Some(id);
            invert_cond = true;
        } else if ifi.on_true.is_empty()
            && let Some(id) = single_continue(&ifi.on_false)
        {
            outer_loop_id = Some(id);
        } else if let Some(id) = single_continue(&ifi.on_true)
            && !ifi.on_false.is_empty()
        {
            outer_loop_id = Some(id);
            invert_cond = true;
            body_from_if = Some(ifi.on_false.clone());
        } else if let Some(id) = single_continue(&ifi.on_false)
            && !ifi.on_true.is_empty()
        {
            outer_loop_id = Some(id);
            body_from_if = Some(ifi.on_true.clone());
        } else if commands.len() > 1
            && let Some(trailing) = arena
                .get(commands[commands.len() - 1])
                .as_any()
                .downcast_ref::<ContinueItem>()
                .map(|cont| cont.loop_id)
            && trailing != whi_loop_id
        {
            if ifi.on_false.is_empty() && !ifi.on_true.is_empty() {
                outer_loop_id = Some(trailing);
                body_from_if = Some(ifi.on_true.clone());
            } else if ifi.on_true.is_empty() && !ifi.on_false.is_empty() {
                outer_loop_id = Some(trailing);
                invert_cond = true;
                body_from_if = Some(ifi.on_false.clone());
            }
            if outer_loop_id.is_some() {
                outer_continuation = Some(commands[1..commands.len() - 1].to_vec());
            }
        }

        Some(WhileRestructurePlan {
            whi_loop_id,
            outer_loop_id: outer_loop_id?,
            invert_cond,
            body_from_if,
            outer_continuation,
            if_expression: ifi.expression,
        })
    }

    /// Counts breaks targeting `loop_id` (Java
    /// `countBreaksOfLoop`).
    #[must_use]
    pub fn count_breaks_of_loop(commands: &[ItemId], loop_id: i64) -> i32 {
        let Some(arena) = current_arena() else {
            return 0;
        };
        let mut count = 0;
        for id in commands {
            let arena_ref = arena.borrow();
            let item = arena_ref.get(*id);
            if item
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some_and(|br| br.loop_id == loop_id)
            {
                count += 1;
            }
            if is_block_item(item)
                && let Some(subs) = block_subs_ref(item)
            {
                for sub in subs {
                    count += Self::count_breaks_of_loop(sub, loop_id);
                }
            }
        }
        count
    }

    /// Inserts `to_insert` before each break of `loop_id`
    /// (Java `insertBeforeBreaksOfLoop`).
    pub fn insert_before_breaks_of_loop(
        commands: &mut Vec<ItemId>,
        loop_id: i64,
        to_insert: &mut Vec<ItemId>,
        clone_items: bool,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
        let inserted_code_exits = to_insert
            .last()
            .is_some_and(|last| is_exit_item(arena.borrow().get(*last)));
        let mut i = 0;
        while i < commands.len() {
            let is_matching_break = arena
                .borrow()
                .get(commands[i])
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some_and(|br| br.loop_id == loop_id);
            if is_matching_break {
                let insert_count = to_insert.len();
                if clone_items {
                    let cloned: Vec<ItemId> = to_insert.clone();
                    for (offset, item) in cloned.into_iter().enumerate() {
                        commands.insert(i + offset, item);
                    }
                } else {
                    let moving = std::mem::take(to_insert);
                    for (offset, item) in moving.into_iter().enumerate() {
                        commands.insert(i + offset, item);
                    }
                }
                if inserted_code_exits {
                    let break_index = i + insert_count;
                    if break_index < commands.len() {
                        commands.remove(break_index);
                    }
                    i += insert_count.saturating_sub(1);
                } else {
                    i += insert_count;
                }
                if !clone_items {
                    return;
                }
            } else if is_block_item(arena.borrow().get(commands[i])) {
                let mut stop = false;
                let mut sub_lists: Vec<Vec<ItemId>> = {
                    let mut arena_b = arena.borrow_mut();
                    block_subs_mut(arena_b.get_mut(commands[i])).map_or_else(Vec::new, |subs| {
                        subs.iter().map(|s| (**s).clone()).collect()
                    })
                };
                for sub in &mut sub_lists {
                    Self::insert_before_breaks_of_loop(sub, loop_id, to_insert, clone_items);
                    if !clone_items && Self::count_breaks_of_loop(sub, loop_id) > 0 {
                        stop = true;
                        break;
                    }
                }
                if !sub_lists.is_empty() {
                    let mut arena_b = arena.borrow_mut();
                    if let Some(subs) = block_subs_mut(arena_b.get_mut(commands[i])) {
                        for (dst, src) in subs.into_iter().zip(sub_lists) {
                            *dst = src;
                        }
                    }
                }
                if stop {
                    return;
                }
            }
            i += 1;
        }
    }
}

/// Extracted restructure decision (Java locals).
struct WhileRestructurePlan {
    whi_loop_id: i64,
    outer_loop_id: i64,
    invert_cond: bool,
    body_from_if: Option<Vec<ItemId>>,
    outer_continuation: Option<Vec<ItemId>>,
    if_expression: ItemId,
}
