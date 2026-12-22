// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch-end fixing of `Graph` (split of
//! `process_switches.rs`): `fixSwitchEnd`.

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::switch_item::SwitchItem;

impl Graph {
    /// Fixes switch ends (Java `fixSwitchEnd`): drops empty
    /// default clauses and trailing case breaks.
    pub fn fix_switch_end(&mut self, sw: &mut SwitchItem) {
        let (arena, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let id = arena.borrow_mut().alloc(Box::new(sw.arena_copy()));
        Self::fix_switch_end_ids(id, sw.loop_ref().borrow().id);
        let processed = {
            let arena = arena.borrow();
            arena
                .get(id)
                .as_any()
                .downcast_ref::<SwitchItem>()
                .map(|s| {
                    (
                        s.case_values.clone(),
                        s.case_commands.clone(),
                        s.values_mapping.clone(),
                        s.additional_default_position,
                        s.additional_default_values.clone(),
                    )
                })
        };
        if let Some((case_values, case_commands, values_mapping, pos, defaults)) = processed {
            sw.case_values = case_values;
            sw.case_commands = case_commands;
            sw.values_mapping = values_mapping;
            sw.additional_default_position = pos;
            sw.additional_default_values = defaults;
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Java fixSwitchEnd phases kept sequential"
    )]
    pub(super) fn fix_switch_end_ids(sw_id: ItemId, loop_id: i64) {
        let Some(arena) = current_arena() else {
            return;
        };
        // Remove empty default clauses (Java breaks after the
        // first removal).
        let mut j = 0;
        loop {
            let snapshot = {
                let arena = arena.borrow();
                let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                    return;
                };
                if j >= swi.case_values.len() {
                    break;
                }
                let is_default = arena
                    .get(swi.case_values[j])
                    .as_any()
                    .downcast_ref::<DefaultItem>()
                    .is_some();
                if is_default {
                    let m = swi.values_mapping[j];
                    let m_usize = usize::try_from(m).unwrap_or(0);
                    let br_dialect = swi.case_commands.get(m_usize).and_then(|commands| {
                        if commands.len() == 1 {
                            arena
                                .get(commands[0])
                                .as_any()
                                .downcast_ref::<BreakItem>()
                                .filter(|br| br.loop_id == loop_id)
                                .map(|br| br.base().dialect.clone())
                        } else {
                            None
                        }
                    });
                    br_dialect.map(|dialect| (m, dialect))
                } else {
                    None
                }
            };
            let Some((m, br_dialect)) = snapshot else {
                j += 1;
                continue;
            };
            let m_usize = usize::try_from(m).unwrap_or(0);
            let break_id = arena
                .borrow_mut()
                .alloc(Box::new(BreakItem::new(br_dialect, None, None, loop_id)));
            let removed_default = {
                let mut arena = arena.borrow_mut();
                let Some(swi) = arena
                    .get_mut(sw_id)
                    .as_any_mut()
                    .downcast_mut::<SwitchItem>()
                else {
                    return;
                };
                swi.case_values.remove(j);
                swi.values_mapping.remove(j);
                let has_other = swi.values_mapping.contains(&m);
                if !has_other {
                    swi.case_commands.remove(m_usize);
                    for vm in &mut swi.values_mapping {
                        if *vm > m {
                            *vm -= 1;
                        }
                    }
                }
                (has_other, break_id)
            };
            let (has_other, break_id) = removed_default;
            if !has_other && j > 0 {
                let needs_break = {
                    let arena = arena.borrow();
                    let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                        return;
                    };
                    let mp = usize::try_from(swi.values_mapping[j - 1]).unwrap_or(0);
                    !swi.case_commands[mp].last().is_some_and(|last| {
                        let item = arena.get(*last);
                        item.as_any().downcast_ref::<BreakItem>().is_some()
                            || item.as_any().downcast_ref::<ContinueItem>().is_some()
                            || is_exit_item(*last)
                    })
                };
                if needs_break {
                    let mut arena = arena.borrow_mut();
                    if let Some(swi) = arena
                        .get_mut(sw_id)
                        .as_any_mut()
                        .downcast_mut::<SwitchItem>()
                    {
                        let mp = usize::try_from(swi.values_mapping[j - 1]).unwrap_or(0);
                        swi.case_commands[mp].push(break_id);
                    }
                }
            }
            break;
        }

        // If the last is default-empty and alone, remove it.
        {
            let should_pop_last = {
                let arena = arena.borrow();
                arena
                    .get(sw_id)
                    .as_any()
                    .downcast_ref::<SwitchItem>()
                    .and_then(|swi| swi.case_commands.last())
                    .and_then(|lastc| lastc.last().copied())
                    .is_some_and(|last| {
                        arena
                            .get(last)
                            .as_any()
                            .downcast_ref::<BreakItem>()
                            .is_some_and(|br| br.loop_id == loop_id)
                    })
            };
            if should_pop_last {
                let mut arena = arena.borrow_mut();
                if let Some(swi) = arena
                    .get_mut(sw_id)
                    .as_any_mut()
                    .downcast_mut::<SwitchItem>()
                    && let Some(lastc) = swi.case_commands.last_mut()
                {
                    lastc.pop();
                }
            }
        }
        let last_empty_default: Option<usize> = {
            let arena = arena.borrow();
            let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                return;
            };
            if swi
                .case_commands
                .last()
                .is_some_and(std::vec::Vec::is_empty)
            {
                let last_index = i32::try_from(swi.case_commands.len() - 1).unwrap_or(i32::MAX);
                swi.values_mapping
                    .iter()
                    .enumerate()
                    .find(|(idx, mapped)| {
                        **mapped == last_index
                            && arena
                                .get(swi.case_values[*idx])
                                .as_any()
                                .downcast_ref::<DefaultItem>()
                                .is_some()
                    })
                    .map(|(idx, _)| idx)
            } else {
                None
            }
        };
        if let Some(default_index) = last_empty_default {
            let (cnt2, last_index) = {
                let arena = arena.borrow();
                let Some(swi) = arena.get(sw_id).as_any().downcast_ref::<SwitchItem>() else {
                    return;
                };
                let last_index = i32::try_from(swi.case_commands.len() - 1).unwrap_or(i32::MAX);
                let cnt2 = swi
                    .values_mapping
                    .iter()
                    .filter(|mapped| **mapped == last_index)
                    .count();
                (cnt2, last_index)
            };
            let _ = last_index;
            let mut arena = arena.borrow_mut();
            if let Some(swi) = arena
                .get_mut(sw_id)
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
            {
                swi.case_values.remove(default_index);
                swi.values_mapping.remove(default_index);
                if cnt2 == 1 {
                    swi.case_commands.pop();
                }
            }
        }

        // Remove last break from the last section.
        let should_pop_last = {
            let arena = arena.borrow();
            arena
                .get(sw_id)
                .as_any()
                .downcast_ref::<SwitchItem>()
                .and_then(|swi| swi.case_commands.last())
                .and_then(|lastc| lastc.last().copied())
                .is_some_and(|last| {
                    arena
                        .get(last)
                        .as_any()
                        .downcast_ref::<BreakItem>()
                        .is_some_and(|br| br.loop_id == loop_id)
                })
        };
        if should_pop_last {
            let mut arena = arena.borrow_mut();
            if let Some(swi) = arena
                .get_mut(sw_id)
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
                && let Some(lastc) = swi.case_commands.last_mut()
            {
                lastc.pop();
            }
        }
    }
}
