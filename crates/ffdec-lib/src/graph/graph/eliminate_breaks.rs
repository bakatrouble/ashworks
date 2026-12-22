// SPDX-License-Identifier: LGPL-3.0-or-later
//! Redundant break/continue elimination of `Graph` (split
//! of `Graph.java`): `removeTrailingContinues` and
//! `eliminateRedundantLabeledBreaks`, called from
//! `finalProcessAfter` at level 0.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::graph::block::{is_block_item, with_block_subs_mut};
use crate::graph::graph::GraphContext;
use crate::graph::item_arena::ensure_unit;
use crate::graph::item_arena::{ItemArena, ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::{LoopItem, loop_info_of, loop_ref_of};
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

use super::fix_switch_end::fix_switch_end;

pub fn remove_trailing_continues(list: &mut [ItemId]) {
    let (_unit, _unit_guard) = ensure_unit();
    remove_trailing_continues_ids(list);
}

#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn remove_trailing_continues_ids(list: &mut [ItemId]) {
    let Some(arena) = current_arena() else {
        return;
    };
    for &id in list.iter() {
        if is_block_item(id) {
            let mut sub_lists: Vec<Vec<ItemId>> = {
                let mut arena = arena.borrow_mut();
                with_block_subs_mut(arena.get_mut(id), |subs| {
                    subs.iter().map(|s| (**s).clone()).collect()
                })
                .unwrap_or_default()
            };
            for sub in &mut sub_lists {
                remove_trailing_continues_ids(sub);
            }
            if !sub_lists.is_empty() {
                let mut arena = arena.borrow_mut();
                with_block_subs_mut(arena.get_mut(id), |subs| {
                    for (dst, src) in subs.iter_mut().zip(sub_lists) {
                        **dst = src;
                    }
                });
            }
        }
        let loop_info = {
            let arena = arena.borrow();
            loop_info_of(&arena, id)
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
        } else if let Some(dowhile) = arena.get_mut(id).as_any_mut().downcast_mut::<DoWhileItem>() {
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

pub fn eliminate_redundant_labeled_breaks<S>(
    commands: &mut [ItemId],
    end_targets: &HashSet<i64, S>,
    loop_id: Option<i64>,
    exit_targets: &HashSet<i64, S>,
    graph: &mut GraphContext,
) where
    S: std::hash::BuildHasher + Clone,
{
    let (_unit, _unit_guard) = ensure_unit();
    eliminate_redundant_labeled_breaks_ids(commands, end_targets, loop_id, exit_targets, graph);
}

fn eliminate_redundant_labeled_breaks_ids<S>(
    commands: &mut [ItemId],
    end_targets: &HashSet<i64, S>,
    loop_id: Option<i64>,
    exit_targets: &HashSet<i64, S>,
    graph: &mut GraphContext,
) where
    S: std::hash::BuildHasher + Clone,
{
    let Some(arena) = current_arena() else {
        return;
    };
    let mut walk = EliminateBreaksWalk {
        arena,
        end_targets,
        loop_id,
        exit_targets,
        continuation_targets: end_targets.clone(),
    };
    let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
    while index >= 0 {
        let i = usize::try_from(index).unwrap_or(0);
        let id = commands[i];
        let was_break = eliminate_breaks_walk_item(&mut walk, id, graph);
        if !was_break {
            walk.continuation_targets = HashSet::with_hasher(walk.end_targets.hasher().clone());
        }
        index -= 1;
    }
}

/// Shared state of [`eliminate_redundant_labeled_breaks_ids`].
struct EliminateBreaksWalk<'a, S> {
    arena: Rc<RefCell<ItemArena>>,
    end_targets: &'a HashSet<i64, S>,
    loop_id: Option<i64>,
    exit_targets: &'a HashSet<i64, S>,
    continuation_targets: HashSet<i64, S>,
}

/// One item of [`eliminate_redundant_labeled_breaks_ids`];
/// `true` when the item was a break.
fn eliminate_breaks_walk_item<S>(
    walk: &mut EliminateBreaksWalk<'_, S>,
    id: ItemId,
    graph: &mut GraphContext,
) -> bool
where
    S: std::hash::BuildHasher + Clone,
{
    // Break item: retarget + continuation bookkeeping.
    let break_loop_id = {
        let mut arena = walk.arena.borrow_mut();
        arena
            .get_mut(id)
            .as_any_mut()
            .downcast_mut::<BreakItem>()
            .map(|br| {
                if let Some(current_loop_id) = walk.loop_id
                    && walk.exit_targets.contains(&br.loop_id)
                {
                    br.loop_id = current_loop_id;
                }
                br.loop_id
            })
    };
    if let Some(break_loop_id) = break_loop_id {
        walk.continuation_targets = {
            let mut targets = HashSet::with_hasher(walk.end_targets.hasher().clone());
            targets.insert(break_loop_id);
            targets
        };
        if walk.loop_id == Some(break_loop_id) {
            walk.continuation_targets
                .extend(walk.exit_targets.iter().copied());
        }
        return true;
    }
    // Switch item: take case lists out, recurse, put back.
    let switch_taken: Option<(i64, Vec<Vec<ItemId>>)> = {
        let mut arena = walk.arena.borrow_mut();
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
        let switch_exit_targets = walk.continuation_targets.clone();
        let case_count = case_commands.len();
        for (c, case_cmds) in case_commands.iter_mut().enumerate() {
            let mut case_end_targets = HashSet::with_hasher(walk.end_targets.hasher().clone());
            if c + 1 == case_count {
                case_end_targets.insert(switch_loop_id);
                case_end_targets.extend(switch_exit_targets.iter().copied());
            }
            eliminate_redundant_labeled_breaks_ids(
                case_cmds,
                &case_end_targets,
                Some(switch_loop_id),
                &switch_exit_targets,
                graph,
            );
        }
        let mut arena = walk.arena.borrow_mut();
        if let Some(switch_item) = arena.get_mut(id).as_any_mut().downcast_mut::<SwitchItem>() {
            switch_item.case_commands = case_commands;
            fix_switch_end(graph, switch_item);
        }
    } else {
        eliminate_breaks_walk_if_block(walk, id, graph);
    }
    false
}

/// If/block phases of [`eliminate_breaks_walk_item`].
fn eliminate_breaks_walk_if_block<S>(
    walk: &mut EliminateBreaksWalk<'_, S>,
    id: ItemId,
    graph: &mut GraphContext,
) where
    S: std::hash::BuildHasher + Clone,
{
    // If item: take branch lists out, recurse, put back.
    let if_taken: Option<(Vec<ItemId>, Vec<ItemId>)> = {
        let mut arena = walk.arena.borrow_mut();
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
        eliminate_redundant_labeled_breaks_ids(
            &mut on_true,
            &walk.continuation_targets,
            walk.loop_id,
            walk.exit_targets,
            graph,
        );
        eliminate_redundant_labeled_breaks_ids(
            &mut on_false,
            &walk.continuation_targets,
            walk.loop_id,
            walk.exit_targets,
            graph,
        );
        let mut arena = walk.arena.borrow_mut();
        if let Some(ifi) = arena.get_mut(id).as_any_mut().downcast_mut::<IfItem>() {
            ifi.on_true = on_true;
            ifi.on_false = on_false;
        }
    } else if is_block_item(id) {
        let nested_loop_id = {
            let arena = walk.arena.borrow();
            loop_ref_of(&arena, id).map(|lr| lr.borrow().id)
        };
        let mut sub_lists: Vec<Vec<ItemId>> = {
            let mut arena = walk.arena.borrow_mut();
            with_block_subs_mut(arena.get_mut(id), |subs| {
                subs.iter().map(|s| (**s).clone()).collect()
            })
            .unwrap_or_default()
        };
        for sub in &mut sub_lists {
            eliminate_redundant_labeled_breaks_ids(
                sub,
                &HashSet::new(),
                nested_loop_id,
                &HashSet::new(),
                graph,
            );
        }
        if !sub_lists.is_empty() {
            let mut arena = walk.arena.borrow_mut();
            with_block_subs_mut(arena.get_mut(id), |subs| {
                for (dst, src) in subs.iter_mut().zip(sub_lists) {
                    **dst = src;
                }
            });
        }
    }
}
