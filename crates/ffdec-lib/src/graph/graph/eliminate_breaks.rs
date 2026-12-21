// SPDX-License-Identifier: LGPL-3.0-or-later
//! Redundant break/continue elimination of `Graph` (split
//! of `Graph.java`): `removeTrailingContinues` and
//! `eliminateRedundantLabeledBreaks`, called from
//! `finalProcessAfter` at level 0.

use std::collections::HashSet;

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, current_arena, ids_from_boxes, ids_to_boxes};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::{LoopItem, as_loop_item};
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

impl Graph {
    /// Removes redundant continues at base-body ends (Java
    /// `removeTrailingContinues`).
    pub fn remove_trailing_continues(list: &mut Vec<Box<dyn GraphTargetItem>>) {
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(list));
        Self::remove_trailing_continues_ids(&mut ids);
        *list = ids_to_boxes(&ids);
    }

    #[expect(
        clippy::needless_range_loop,
        clippy::cognitive_complexity,
        reason = "Java removeTrailingContinues phases kept sequential"
    )]
    fn remove_trailing_continues_ids(list: &mut [ItemId]) {
        let Some(arena) = current_arena() else {
            return;
        };
        for idx in 0..list.len() {
            let id = list[idx];
            if is_block_item(arena.borrow().get(id)) {
                let mut sub_lists: Vec<Vec<ItemId>> = {
                    let mut arena = arena.borrow_mut();
                    block_subs_mut(arena.get_mut(id)).map_or_else(Vec::new, |subs| {
                        subs.iter().map(|s| (**s).clone()).collect()
                    })
                };
                for sub in &mut sub_lists {
                    Self::remove_trailing_continues_ids(sub);
                }
                if !sub_lists.is_empty() {
                    let mut arena = arena.borrow_mut();
                    if let Some(subs) = block_subs_mut(arena.get_mut(id)) {
                        for (dst, src) in subs.into_iter().zip(sub_lists) {
                            *dst = src;
                        }
                    }
                }
            }
            let loop_info = {
                let arena = arena.borrow();
                as_loop_item(arena.get(id))
                    .map(|li| (li.loop_ref().borrow().id, li.has_base_body()))
            };
            let Some((loop_id, has_body)) = loop_info else {
                continue;
            };
            if !has_body {
                continue;
            }
            // Trailing-continue pop per concrete loop body
            // (immut check first, then the pop under a fresh
            // mutable borrow; arena borrows never nest).
            let should_pop = {
                let arena = arena.borrow();
                let item = arena.get(id);
                let last_id = if let Some(whi) = item.as_any().downcast_ref::<WhileItem>() {
                    whi.commands.as_ref().and_then(|b| b.last().copied())
                } else if let Some(dowhile) = item.as_any().downcast_ref::<DoWhileItem>() {
                    dowhile.commands.as_ref().and_then(|b| b.last().copied())
                } else if let Some(fori) = item.as_any().downcast_ref::<ForItem>() {
                    fori.commands.as_ref().and_then(|b| b.last().copied())
                } else if let Some(universal) = item.as_any().downcast_ref::<UniversalLoopItem>() {
                    universal
                        .while_item()
                        .commands
                        .as_ref()
                        .and_then(|b| b.last().copied())
                } else {
                    None
                };
                last_id.is_some_and(|last| {
                    arena
                        .get(last)
                        .as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some_and(|cont| cont.loop_id == loop_id)
                })
            };
            if !should_pop {
                continue;
            }
            let mut arena = arena.borrow_mut();
            if let Some(whi) = arena.get_mut(id).as_any_mut().downcast_mut::<WhileItem>() {
                if let Some(body) = whi.commands.as_mut() {
                    body.pop();
                }
            } else if let Some(universal) = arena
                .get_mut(id)
                .as_any_mut()
                .downcast_mut::<UniversalLoopItem>()
            {
                let mut body = universal.take_commands();
                body.pop();
                universal.set_commands(body);
            } else if let Some(dowhile) =
                arena.get_mut(id).as_any_mut().downcast_mut::<DoWhileItem>()
            {
                if let Some(body) = dowhile.commands.as_mut() {
                    body.pop();
                }
            } else if let Some(fori) = arena.get_mut(id).as_any_mut().downcast_mut::<ForItem>()
                && let Some(body) = fori.commands.as_mut()
            {
                body.pop();
            }
        }
    }

    /// Eliminates redundant labeled breaks (Java
    /// `eliminateRedundantLabeledBreaks`).
    pub fn eliminate_redundant_labeled_breaks(
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        end_targets: &HashSet<i64>,
        loop_id: Option<i64>,
        exit_targets: &HashSet<i64>,
        graph: &mut Graph,
    ) {
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(commands));
        Self::eliminate_redundant_labeled_breaks_ids(
            &mut ids,
            end_targets,
            loop_id,
            exit_targets,
            graph,
        );
        *commands = ids_to_boxes(&ids);
    }

    #[expect(
        clippy::too_many_lines,
        clippy::needless_range_loop,
        reason = "Java eliminateRedundantLabeledBreaks phases kept sequential"
    )]
    fn eliminate_redundant_labeled_breaks_ids(
        commands: &mut [ItemId],
        end_targets: &HashSet<i64>,
        loop_id: Option<i64>,
        exit_targets: &HashSet<i64>,
        graph: &mut Graph,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
        let mut continuation_targets: HashSet<i64> = end_targets.clone();
        let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
        while index >= 0 {
            let i = usize::try_from(index).unwrap_or(0);
            let id = commands[i];
            // Break item: retarget + continuation bookkeeping.
            let break_loop_id = {
                let mut arena = arena.borrow_mut();
                arena
                    .get_mut(id)
                    .as_any_mut()
                    .downcast_mut::<BreakItem>()
                    .map(|br| {
                        if let Some(current_loop_id) = loop_id
                            && exit_targets.contains(&br.loop_id)
                        {
                            br.loop_id = current_loop_id;
                        }
                        br.loop_id
                    })
            };
            if let Some(break_loop_id) = break_loop_id {
                continuation_targets = HashSet::from([break_loop_id]);
                if loop_id == Some(break_loop_id) {
                    continuation_targets.extend(exit_targets.iter().copied());
                }
                index -= 1;
                continue;
            }
            // Switch item: take case lists out, recurse, put back.
            let switch_taken: Option<(i64, Vec<Vec<ItemId>>)> = {
                let mut arena = arena.borrow_mut();
                arena
                    .get_mut(id)
                    .as_any_mut()
                    .downcast_mut::<SwitchItem>()
                    .map(|switch_item| {
                        let lid = switch_item.loop_ref().borrow().id;
                        (lid, std::mem::take(&mut switch_item.case_commands))
                    })
            };
            if let Some((switch_loop_id, mut case_commands)) = switch_taken {
                let switch_exit_targets = continuation_targets.clone();
                let case_count = case_commands.len();
                for c in 0..case_count {
                    let mut case_end_targets = HashSet::new();
                    if c + 1 == case_count {
                        case_end_targets.insert(switch_loop_id);
                        case_end_targets.extend(switch_exit_targets.iter().copied());
                    }
                    Self::eliminate_redundant_labeled_breaks_ids(
                        &mut case_commands[c],
                        &case_end_targets,
                        Some(switch_loop_id),
                        &switch_exit_targets,
                        graph,
                    );
                }
                let mut arena = arena.borrow_mut();
                if let Some(switch_item) =
                    arena.get_mut(id).as_any_mut().downcast_mut::<SwitchItem>()
                {
                    switch_item.case_commands = case_commands;
                    graph.fix_switch_end(switch_item);
                }
            } else {
                // If item: take branch lists out, recurse, put back.
                let if_taken: Option<(Vec<ItemId>, Vec<ItemId>)> = {
                    let mut arena = arena.borrow_mut();
                    arena
                        .get_mut(id)
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .map(|ifi| {
                            (
                                std::mem::take(&mut ifi.on_true),
                                std::mem::take(&mut ifi.on_false),
                            )
                        })
                };
                if let Some((mut on_true, mut on_false)) = if_taken {
                    Self::eliminate_redundant_labeled_breaks_ids(
                        &mut on_true,
                        &continuation_targets,
                        loop_id,
                        exit_targets,
                        graph,
                    );
                    Self::eliminate_redundant_labeled_breaks_ids(
                        &mut on_false,
                        &continuation_targets,
                        loop_id,
                        exit_targets,
                        graph,
                    );
                    let mut arena = arena.borrow_mut();
                    if let Some(ifi) = arena.get_mut(id).as_any_mut().downcast_mut::<IfItem>() {
                        ifi.on_true = on_true;
                        ifi.on_false = on_false;
                    }
                } else if is_block_item(arena.borrow().get(id)) {
                    let nested_loop_id = {
                        let arena = arena.borrow();
                        as_loop_item(arena.get(id)).map(|li| li.loop_ref().borrow().id)
                    };
                    let mut sub_lists: Vec<Vec<ItemId>> = {
                        let mut arena = arena.borrow_mut();
                        block_subs_mut(arena.get_mut(id)).map_or_else(Vec::new, |subs| {
                            subs.iter().map(|s| (**s).clone()).collect()
                        })
                    };
                    for sub in &mut sub_lists {
                        Self::eliminate_redundant_labeled_breaks_ids(
                            sub,
                            &HashSet::new(),
                            nested_loop_id,
                            &HashSet::new(),
                            graph,
                        );
                    }
                    if !sub_lists.is_empty() {
                        let mut arena = arena.borrow_mut();
                        if let Some(subs) = block_subs_mut(arena.get_mut(id)) {
                            for (dst, src) in subs.into_iter().zip(sub_lists) {
                                *dst = src;
                            }
                        }
                    }
                }
            }
            continuation_targets = HashSet::new();
            index -= 1;
        }
    }
}
