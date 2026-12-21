// SPDX-License-Identifier: LGPL-3.0-or-later
//! While-true/outer-continue restructuring of `Graph`
//! (split of `Graph.java`): `restructureWhileTrueContinueOuter`,
//! `countBreaksOfLoop`, `insertBeforeBreaksOfLoop`.
//!
//! Java mutates live lists; here the while item's command
//! list is taken out, restructured, and put back (items are
//! cloned boxes where Java shares references).

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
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
        let mut i = 0;
        while i < list.len() {
            let Some(mut plan) = Self::while_restructure_plan(list[i].as_ref()) else {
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
            let has_commands = list[i]
                .as_any()
                .downcast_ref::<WhileItem>()
                .and_then(|whi| whi.commands.as_ref())
                .is_some();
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
            // `restructure_while_true_continue_outer`).
            let mut after: Vec<Box<dyn GraphTargetItem>> = list.split_off(i + 1);
            while after.last().is_some_and(|last| {
                last.as_any()
                    .downcast_ref::<ContinueItem>()
                    .is_some_and(|cont| cont.loop_id == outer_loop_id)
            }) {
                after.pop();
            }

            // Mutate the while commands.
            let Some(whi) = list[i].as_any_mut().downcast_mut::<WhileItem>() else {
                i += 1;
                continue;
            };
            let Some(commands) = whi.commands.as_mut() else {
                i += 1;
                continue;
            };
            if plan.outer_continuation.is_some() {
                *commands = plan.body_from_if.take().unwrap_or_default();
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
            Self::change_continue_to_break(commands, outer_loop_id, whi_loop_id, self);
            let break_count = Self::count_breaks_of_loop(commands, whi_loop_id);
            if !after.is_empty() {
                if break_count == 1 {
                    Self::insert_before_breaks_of_loop(commands, whi_loop_id, &mut after, false);
                } else if break_count > 1 {
                    Self::insert_before_breaks_of_loop(commands, whi_loop_id, &mut after, true);
                }
                // break_count == 0: unreachable after — dropped (Java).
            }

            // New condition from the if expression.
            let expr = if plan.invert_cond {
                plan.if_expression.invert(None)
            } else {
                plan.if_expression
            };
            let Some(whi) = list[i].as_any_mut().downcast_mut::<WhileItem>() else {
                i += 1;
                continue;
            };
            whi.expression = Some(vec![expr]);

            list.truncate(i + 1);
            if let Some(outer_continuation) = plan.outer_continuation.take() {
                list.extend(outer_continuation);
            }
            i += 1;
        }
    }

    /// Extracts the restructure decision for a while item
    /// (Java inline phase of `restructureWhileTrueContinueOuter`).
    fn while_restructure_plan(item: &dyn GraphTargetItem) -> Option<WhileRestructurePlan> {
        let whi = item.as_any().downcast_ref::<WhileItem>()?;
        let whi_loop_id = whi.loop_ref().borrow().id;
        let expression = whi.expression.as_ref()?;
        let last_expr = expression.last()?;
        last_expr.as_any().downcast_ref::<TrueItem>()?;
        let commands = whi.commands.as_ref()?;
        if commands.is_empty() {
            return None;
        }
        // By reference: the plan clones only the branch items
        // and expression it keeps (`body_from_if` /
        // `if_expression`); cloning the whole `IfItem` first
        // deep-cloned both branches for nothing.
        let ifi = commands[0].as_any().downcast_ref::<IfItem>()?;
        let mut outer_loop_id: Option<i64> = None;
        let mut invert_cond = false;
        let mut body_from_if: Option<Vec<Box<dyn GraphTargetItem>>> = None;
        let mut outer_continuation: Option<Vec<Box<dyn GraphTargetItem>>> = None;

        let single_continue = |branch: &[Box<dyn GraphTargetItem>]| {
            if branch.len() == 1 {
                branch[0]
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
            body_from_if = Some(ifi.on_false.iter().map(|i| i.clone_box()).collect());
        } else if let Some(id) = single_continue(&ifi.on_false)
            && !ifi.on_true.is_empty()
        {
            outer_loop_id = Some(id);
            body_from_if = Some(ifi.on_true.iter().map(|i| i.clone_box()).collect());
        } else if commands.len() > 1
            && let Some(trailing) = commands[commands.len() - 1]
                .as_any()
                .downcast_ref::<ContinueItem>()
                .map(|cont| cont.loop_id)
            && trailing != whi_loop_id
        {
            if ifi.on_false.is_empty() && !ifi.on_true.is_empty() {
                outer_loop_id = Some(trailing);
                body_from_if = Some(ifi.on_true.iter().map(|i| i.clone_box()).collect());
            } else if ifi.on_true.is_empty() && !ifi.on_false.is_empty() {
                outer_loop_id = Some(trailing);
                invert_cond = true;
                body_from_if = Some(ifi.on_false.iter().map(|i| i.clone_box()).collect());
            }
            if outer_loop_id.is_some() {
                outer_continuation = Some(
                    commands[1..commands.len() - 1]
                        .iter()
                        .map(|item| item.clone_box())
                        .collect(),
                );
            }
        }

        Some(WhileRestructurePlan {
            whi_loop_id,
            outer_loop_id: outer_loop_id?,
            invert_cond,
            body_from_if,
            outer_continuation,
            if_expression: ifi.expression.clone_box(),
        })
    }

    /// Counts breaks targeting `loop_id` (Java
    /// `countBreaksOfLoop`).
    #[must_use]
    pub fn count_breaks_of_loop(commands: &[Box<dyn GraphTargetItem>], loop_id: i64) -> i32 {
        let mut count = 0;
        for item in commands {
            if item
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some_and(|br| br.loop_id == loop_id)
            {
                count += 1;
            }
            if is_block_item(item.as_ref())
                && let Some(subs) = crate::graph::block::block_subs_ref(item.as_ref())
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
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        loop_id: i64,
        to_insert: &mut Vec<Box<dyn GraphTargetItem>>,
        clone_items: bool,
    ) {
        let inserted_code_exits = to_insert
            .last()
            .is_some_and(|last| is_exit_item(last.as_ref()));
        let mut i = 0;
        while i < commands.len() {
            let is_matching_break = commands[i]
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some_and(|br| br.loop_id == loop_id);
            if is_matching_break {
                let insert_count = to_insert.len();
                if clone_items {
                    let cloned: Vec<Box<dyn GraphTargetItem>> =
                        to_insert.iter().map(|item| item.clone_box()).collect();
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
            } else if is_block_item(commands[i].as_ref()) {
                let mut stop = false;
                if let Some(subs) = block_subs_mut(&mut commands[i]) {
                    for sub in subs {
                        Self::insert_before_breaks_of_loop(sub, loop_id, to_insert, clone_items);
                        if !clone_items && Self::count_breaks_of_loop(sub, loop_id) > 0 {
                            stop = true;
                            break;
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
    body_from_if: Option<Vec<Box<dyn GraphTargetItem>>>,
    outer_continuation: Option<Vec<Box<dyn GraphTargetItem>>>,
    if_expression: Box<dyn GraphTargetItem>,
}
