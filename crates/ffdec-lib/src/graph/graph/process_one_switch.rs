// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-switch processing of `processSwitches` (split of
//! `graph/graph/process_switches.rs`).

use crate::graph::graph::Graph;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::switch_item::SwitchItem;

use super::process_switches::is_continue_or_exit;

impl Graph {
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java processSwitches per-switch phases kept sequential"
    )]
    pub(super) fn process_one_switch_ids(
        &mut self,
        sw_id: ItemId,
        list: &mut Vec<ItemId>,
        i: usize,
        last_loop_id: i64,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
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
            if let Some(br) = crate::graph::unit_arena::must_rc(*item)
                .as_any()
                .downcast_ref::<BreakItem>()
                && br.loop_id == loop_id
            {
                break_count += 1;
                if break_count > 2 {
                    return;
                }
            }
        }
        {
            let arena = arena.borrow();
            let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                return;
            };
            if let Some(last_commands) = swi.case_commands.last() {
                if last_commands.is_empty() && break_count > 0 {
                    return;
                }
                if break_count > 0
                    && last_commands
                        .last()
                        .is_some_and(|last| !is_continue_or_exit(arena.get(*last)))
                {
                    return;
                }
            }
        }

        let mut break_case_index: i32 = -1;
        {
            let arena = arena.borrow();
            let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                return;
            };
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
                            .is_some_and(|last| !is_continue_or_exit(arena.get(*last))))
                {
                    break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
                    break;
                }
            }
        }

        if break_count == 2 {
            if break_case_index <= 0 {
                return;
            }
            let prev = usize::try_from(break_case_index - 1).unwrap_or(0);
            let should_pop = {
                let arena = arena.borrow();
                let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                    return;
                };
                if swi.case_commands[prev].is_empty() {
                    return;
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
                return;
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

        let has_continues = {
            let arena = arena.borrow();
            let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                return;
            };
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

        if has_continues && !self.supports_labeled_breaks_and_continues() {
            let mut loop_control_moved = false;
            if break_case_index > -1 && Self::is_default_only_case_ids(sw_id, break_case_index) {
                let case_index = usize::try_from(break_case_index).unwrap_or(0);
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
                    && Self::is_loop_control(arena.borrow().get(last_id), last_loop_id)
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
                    Self::fix_switch_end_ids(sw_id, loop_id);
                    // Box is out of the list; inserting at i puts
                    // the command right after the switch on return.
                    list.insert(i, last_id);
                    loop_control_moved = true;
                }
            }
            if loop_control_moved {
                return;
            }
        }

        if has_continues {
            // Collect replacement sites first (arena borrows
            // must not nest), then assign fresh break ids.
            let replace_cases: Vec<usize> = {
                let arena = arena.borrow();
                let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                    return;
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
                                .is_some_and(|cnt| cnt.loop_id == last_loop_id)
                        })?;
                        Some(c)
                    })
                    .collect()
            };
            let mut arena = arena.borrow_mut();
            let dialect = self.dialect.clone();
            let replacements: Vec<ItemId> = replace_cases
                .iter()
                .map(|_| {
                    arena.alloc(Box::new(BreakItem::new(
                        dialect.clone(),
                        None,
                        None,
                        loop_id,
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
        }

        if has_continues && break_case_index > -1 && i < list.len() {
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
                is_exit_item(arena.get(*last))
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
                    self.dialect.clone(),
                    None,
                    None,
                    loop_id,
                ))))
            };
            let case_index = usize::try_from(break_case_index).unwrap_or(0);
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
        Self::fix_switch_end_ids(sw_id, loop_id);
    }
}
