// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-switch processing of `processSwitches` (split of
//! `graph/graph/process_switches.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::item_arena::{ItemArena, ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::switch_item::SwitchItem;

use super::fix_switch_end::fix_switch_end_ids;
use super::hooks_dispatch::supports_labeled_breaks_and_continues;
use super::process_switches::is_continue_or_exit;
use super::process_switches::is_default_only_case_ids;
use super::process_switches::is_loop_control;
use crate::graph::unit_arena::must_rc;

struct SwitchPhaseCtx {
    loop_id: i64,
    break_case_index: i32,
    last_loop_id: i64,
}

fn phase_switch_scan(arena: &Rc<RefCell<ItemArena>>, sw_id: ItemId) -> Option<(i64, i32)> {
    let loop_id = {
        let arena = arena.borrow();
        arena
            .get(sw_id)
            .as_any()
            .downcast_ref::<SwitchItem>()
            .map_or(0, |swi| swi.loop_ref().borrow().id)
    };
    let all_items = arena.borrow().get(sw_id).get_all_sub_items_recursively();
    let mut break_count = 0;
    for item in &all_items {
        if let Some(br) = must_rc(*item).as_any().downcast_ref::<BreakItem>()
            && br.loop_id == loop_id
        {
            break_count += 1;
            if break_count > 2 {
                return None;
            }
        }
    }
    {
        let arena = arena.borrow();
        let swi = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>()?;
        if let Some(last_commands) = swi.case_commands.last() {
            if last_commands.is_empty() && break_count > 0 {
                return None;
            }
            if break_count > 0
                && last_commands
                    .last()
                    .is_some_and(|last| !is_continue_or_exit(*last))
            {
                return None;
            }
        }
    }
    Some((loop_id, break_count))
}

fn phase_switch_break_index(
    arena: &Rc<RefCell<ItemArena>>,
    sw_id: ItemId,
    loop_id: i64,
    break_count: i32,
) -> Option<i32> {
    let mut break_case_index: i32 = -1;
    {
        let arena = arena.borrow();
        let swi = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>()?;
        for (c, commands) in swi.case_commands.iter().enumerate() {
            if !commands.is_empty()
                && let Some(last) = commands.last()
                && arena
                    .get(*last)
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .is_some_and(|br| br.loop_id == loop_id)
                && commands.len() == 1
            {
                break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
                break;
            }
            if c + 1 == swi.case_commands.len()
                && (commands.is_empty()
                    || commands
                        .last()
                        .is_some_and(|last| !is_continue_or_exit(*last)))
            {
                break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
                break;
            }
        }
    }
    if break_count == 2 {
        if break_case_index <= 0 {
            return None;
        }
        let prev = usize::try_from(break_case_index - 1).unwrap_or(0);
        let should_pop = {
            let arena = arena.borrow();
            let swi = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>()?;
            if swi.case_commands[prev].is_empty() {
                return None;
            }
            match swi.case_commands[prev].last() {
                Some(tail) => arena
                    .get(*tail)
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .is_some_and(|br| br.loop_id == loop_id),
                None => false,
            }
        };
        if !should_pop {
            return None;
        }
        let mut arena = arena.borrow_mut();
        if let Some(swi) = arena
            .get_mut(sw_id)
            .as_any_mut()
            .downcast_mut::<SwitchItem>()
            && prev < swi.case_commands.len()
        {
            swi.case_commands[prev].pop();
        }
    }
    Some(break_case_index)
}

fn phase_switch_continues(
    arena: &Rc<RefCell<ItemArena>>,
    graph: &mut GraphContext,
    sw_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
    ctx: &SwitchPhaseCtx,
) -> bool {
    let Some(has_continues) = switch_has_continues(arena, sw_id, ctx.last_loop_id) else {
        return false;
    };
    if has_continues
        && !supports_labeled_breaks_and_continues(graph)
        && move_default_loop_control(arena, sw_id, list, i, ctx)
    {
        return false;
    }
    if has_continues && !replace_case_continues(arena, graph, sw_id, ctx) {
        return false;
    }
    if has_continues && ctx.break_case_index > -1 && i < list.len() {
        move_tail_into_break_case(arena, graph, sw_id, list, i, ctx);
    }
    true
}

/// Whether any case ends in a continue of the last loop.
fn switch_has_continues(
    arena: &Rc<RefCell<ItemArena>>,
    sw_id: ItemId,
    last_loop_id: i64,
) -> Option<bool> {
    let has_continues = {
        let arena = arena.borrow();
        let swi = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>()?;
        swi.case_commands.iter().any(|commands| {
            commands.last().is_some_and(|last| {
                arena
                    .get(*last)
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .is_some_and(|cnt| cnt.loop_id == last_loop_id)
            })
        })
    };
    Some(has_continues)
}

/// Moves a default-case loop control after the switch.
fn move_default_loop_control(
    arena: &Rc<RefCell<ItemArena>>,
    sw_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
    ctx: &SwitchPhaseCtx,
) -> bool {
    let mut loop_control_moved = false;
    if ctx.break_case_index > -1 && is_default_only_case_ids(sw_id, ctx.break_case_index) {
        let case_index = usize::try_from(ctx.break_case_index).unwrap_or(0);
        let last_id = {
            let arena = arena.borrow();
            arena
                .get(sw_id)
                .as_any()
                .downcast_ref::<SwitchItem>()
                .and_then(|swi| swi.case_commands.get(case_index))
                .and_then(|commands| commands.last().copied())
        };
        if let Some(last_id) = last_id
            && is_loop_control(last_id, ctx.last_loop_id)
        {
            {
                let mut arena = arena.borrow_mut();
                if let Some(swi) = arena
                    .get_mut(sw_id)
                    .as_any_mut()
                    .downcast_mut::<SwitchItem>()
                    && let Some(commands) = swi.case_commands.get_mut(case_index)
                {
                    commands.pop();
                }
            }
            fix_switch_end_ids(sw_id, ctx.loop_id);
            // Box is out of the list; inserting at i puts
            // the command right after the switch on return.
            list.insert(i, last_id);
            loop_control_moved = true;
        }
    }
    if loop_control_moved {
        return true;
    }
    loop_control_moved
}

/// Replaces case-trailing continues with fresh breaks.
fn replace_case_continues(
    arena: &Rc<RefCell<ItemArena>>,
    graph: &mut GraphContext,
    sw_id: ItemId,
    ctx: &SwitchPhaseCtx,
) -> bool {
    // Collect replacement sites first (arena borrows
    // must not nest), then assign fresh break ids.
    let replace_cases: Vec<usize> = {
        let arena = arena.borrow();
        let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
            return false;
        };
        swi.case_commands
            .iter()
            .enumerate()
            .filter_map(|(c, commands)| {
                commands.last().filter(|last| {
                    arena
                        .get(**last)
                        .as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some_and(|cnt| cnt.loop_id == ctx.last_loop_id)
                })?;
                Some(c)
            })
            .collect()
    };
    let mut arena = arena.borrow_mut();
    let dialect = graph.dialect.clone();
    let replacements: Vec<ItemId> = replace_cases
        .iter()
        .map(|_| {
            arena.alloc(Box::new(BreakItem::new(
                dialect.clone(),
                None,
                None,
                ctx.loop_id,
            )))
        })
        .collect();
    if let Some(swi) = arena
        .get_mut(sw_id)
        .as_any_mut()
        .downcast_mut::<SwitchItem>()
    {
        for (c, break_id) in replace_cases.into_iter().zip(replacements) {
            let at = swi.case_commands[c].len() - 1;
            swi.case_commands[c][at] = break_id;
        }
    }
    true
}

/// Moves the tail into the break case.
fn move_tail_into_break_case(
    arena: &Rc<RefCell<ItemArena>>,
    graph: &mut GraphContext,
    sw_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
    ctx: &SwitchPhaseCtx,
) {
    let continue_on_end = list.last().is_some_and(|item| {
        arena
            .borrow()
            .get(*item)
            .as_any()
            .downcast_ref::<ContinueItem>()
            .is_some()
    });
    let size = list.len();
    let move_count = size - i - usize::from(continue_on_end);
    let mut to_add: Vec<ItemId> = Vec::new();
    for _ in 0..move_count {
        to_add.push(list.remove(i));
    }
    let to_add_is_exit_or_break = to_add.last().is_some_and(|last| {
        let arena = arena.borrow();
        is_exit_item(*last)
            || arena
                .get(*last)
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some()
    });
    let new_break_id = if to_add_is_exit_or_break {
        None
    } else {
        Some(arena.borrow_mut().alloc(Box::new(BreakItem::new(
            graph.dialect.clone(),
            None,
            None,
            ctx.loop_id,
        ))))
    };
    let case_index = usize::try_from(ctx.break_case_index).unwrap_or(0);
    let target_last_is_break = {
        let arena = arena.borrow();
        arena
            .get(sw_id)
            .as_any()
            .downcast_ref::<SwitchItem>()
            .and_then(|swi| swi.case_commands.get(case_index))
            .and_then(|commands| commands.last().copied())
            .is_some_and(|last| {
                arena
                    .get(last)
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .is_some()
            })
    };
    let mut arena = arena.borrow_mut();
    if let Some(swi) = arena
        .get_mut(sw_id)
        .as_any_mut()
        .downcast_mut::<SwitchItem>()
    {
        let target = &mut swi.case_commands[case_index];
        if target_last_is_break {
            target.pop();
        }
        target.extend(to_add);
        if let Some(break_id) = new_break_id {
            target.push(break_id);
        }
    }
}

pub(super) fn process_one_switch_ids(
    graph: &mut GraphContext,
    sw_id: ItemId,
    list: &mut Vec<ItemId>,
    i: usize,
    last_loop_id: i64,
) {
    let Some(arena) = current_arena() else {
        return;
    };
    let Some((loop_id, break_count)) = phase_switch_scan(&arena, sw_id) else {
        return;
    };
    let Some(break_case_index) = phase_switch_break_index(&arena, sw_id, loop_id, break_count)
    else {
        return;
    };
    let ctx = SwitchPhaseCtx {
        loop_id,
        break_case_index,
        last_loop_id,
    };
    if !phase_switch_continues(&arena, graph, sw_id, list, i, &ctx) {
        return;
    }
    fix_switch_end_ids(sw_id, loop_id);
}
