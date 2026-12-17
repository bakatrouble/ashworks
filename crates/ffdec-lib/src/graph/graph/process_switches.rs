// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch processing of `Graph` (split of `Graph.java`):
//! `processSwitches`, `processOther`, `fixSwitchEnd`, and the
//! labeled-break support hooks.
//!
//! The switch item is taken out of the list while processing
//! (its fields are mutated and following commands may move
//! into a case); indices are adjusted so the resulting order
//! matches Java's in-place list edits.

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::switch_item::SwitchItem;

impl Graph {
    /// Processes switches (Java `processSwitches(List)`).
    pub fn process_switches(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>) {
        self.process_switches_with_loop(list, -1);
    }

    /// Processes switches (Java `processSwitches(List, long)`):
    /// converts case-final continues of `last_loop_id` into
    /// breaks of the switch loop and moves following commands
    /// into the break case.
    pub fn process_switches_with_loop(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        last_loop_id: i64,
    ) {
        let mut i = 0;
        while i < list.len() {
            if list[i].as_any().downcast_ref::<SwitchItem>().is_some() {
                let mut boxed = list.remove(i);
                let Some(swi) = boxed.as_any_mut().downcast_mut::<SwitchItem>() else {
                    list.insert(i, boxed);
                    i += 1;
                    continue;
                };
                self.process_one_switch(swi, list, i, last_loop_id);
                list.insert(i, boxed);
            } else if let Some(ifi) = list[i].as_any_mut().downcast_mut::<IfItem>() {
                self.process_switches_with_loop(&mut ifi.on_true, last_loop_id);
                self.process_switches_with_loop(&mut ifi.on_false, last_loop_id);
            }
            i += 1;
        }
    }

    /// One switch item (Java inline phases of `processSwitches`
    /// for a `SwitchItem`); `list` currently lacks the switch
    /// box (it sits at index `i` logically).
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java processSwitches per-switch phases kept sequential"
    )]
    fn process_one_switch(
        &mut self,
        swi: &mut SwitchItem,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        i: usize,
        last_loop_id: i64,
    ) {
        let loop_id = swi.loop_ref().borrow().id;
        let all_items = swi.get_all_sub_items_recursively();
        let mut break_count = 0;
        for item in &all_items {
            if let Some(br) = item.as_any().downcast_ref::<BreakItem>()
                && br.loop_id == loop_id
            {
                break_count += 1;
                if break_count > 2 {
                    return;
                }
            }
        }
        if let Some(last_commands) = swi.case_commands.last() {
            if last_commands.is_empty() && break_count > 0 {
                return;
            }
            if break_count > 0
                && !last_commands.is_empty()
                && !is_continue_or_exit(last_commands[last_commands.len() - 1].as_ref())
            {
                return;
            }
        }

        let mut break_case_index: i32 = -1;
        for (c, commands) in swi.case_commands.iter().enumerate() {
            if !commands.is_empty()
                && let Some(last) = commands.last()
                && let Some(br) = last.as_any().downcast_ref::<BreakItem>()
                && commands.len() == 1
                && br.loop_id == loop_id
            {
                break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
                break;
            }
            if c + 1 == swi.case_commands.len()
                && (commands.is_empty()
                    || !is_continue_or_exit(commands[commands.len() - 1].as_ref()))
            {
                break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
                break;
            }
        }

        if break_count == 2 {
            if break_case_index <= 0 {
                return;
            }
            let prev = usize::try_from(break_case_index - 1).unwrap_or(0);
            if swi.case_commands[prev].is_empty() {
                return;
            }
            let Some(br) = swi.case_commands[prev]
                .last()
                .and_then(|last| last.as_any().downcast_ref::<BreakItem>())
            else {
                return;
            };
            if br.loop_id != loop_id {
                return;
            }
            swi.case_commands[prev].pop();
        }

        let mut has_continues = false;
        for commands in &swi.case_commands {
            if let Some(last) = commands.last()
                && let Some(cnt) = last.as_any().downcast_ref::<ContinueItem>()
                && cnt.loop_id == last_loop_id
            {
                has_continues = true;
            }
        }

        if has_continues && !self.supports_labeled_breaks_and_continues() {
            let mut loop_control_moved = false;
            if break_case_index > -1 && Self::is_default_only_case(swi, break_case_index) {
                let commands =
                    &mut swi.case_commands[usize::try_from(break_case_index).unwrap_or(0)];
                if let Some(last) = commands.last().map(|item| item.clone_box())
                    && Self::is_loop_control(last.as_ref(), last_loop_id)
                {
                    commands.pop();
                    self.fix_switch_end(swi);
                    // Box is out of the list; inserting at i puts
                    // the command right after the switch on return.
                    list.insert(i, last);
                    loop_control_moved = true;
                }
            }
            if loop_control_moved {
                return;
            }
        }

        if has_continues {
            for commands in &mut swi.case_commands {
                let replace = commands.last().is_some_and(|last| {
                    last.as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some_and(|cnt| cnt.loop_id == last_loop_id)
                });
                if replace {
                    let at = commands.len() - 1;
                    commands[at] =
                        Box::new(BreakItem::new(self.dialect.clone(), None, None, loop_id));
                }
            }
        }

        if has_continues && break_case_index > -1 && i < list.len() {
            let continue_on_end = list
                .last()
                .is_some_and(|item| item.as_any().downcast_ref::<ContinueItem>().is_some());
            let size = list.len();
            let move_count = size - i - usize::from(continue_on_end);
            let mut to_add: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..move_count {
                to_add.push(list.remove(i));
            }
            let target = &mut swi.case_commands[usize::try_from(break_case_index).unwrap_or(0)];
            if target
                .last()
                .is_some_and(|last| last.as_any().downcast_ref::<BreakItem>().is_some())
            {
                target.pop();
            }
            let to_add_is_exit_or_break = to_add.last().is_some_and(|last| {
                is_exit_item(last.as_ref()) || last.as_any().downcast_ref::<BreakItem>().is_some()
            });
            target.extend(to_add);
            if !to_add_is_exit_or_break {
                target.push(Box::new(BreakItem::new(
                    self.dialect.clone(),
                    None,
                    None,
                    loop_id,
                )));
            }
        }
        self.fix_switch_end(swi);
    }

    /// Processes other items (Java `processOther` hook; base
    /// no-op).
    pub fn base_process_other(
        &mut self,
        _list: &mut Vec<Box<dyn GraphTargetItem>>,
        _last_loop_id: i64,
    ) {
    }

    /// Whether labeled breaks/continues are supported (Java
    /// `supportsLabeledBreaksAndContinues` hook; base true).
    #[must_use]
    pub fn base_supports_labeled_breaks_and_continues(&self) -> bool {
        true
    }

    /// Whether the mapped cases of an index are only the
    /// default (Java `isDefaultOnlyCase`).
    fn is_default_only_case(switch_item: &SwitchItem, commands_index: i32) -> bool {
        let mut has_default = false;
        for (i, mapped) in switch_item.values_mapping.iter().enumerate() {
            if *mapped == commands_index {
                if switch_item.case_values[i]
                    .as_any()
                    .downcast_ref::<DefaultItem>()
                    .is_some()
                {
                    has_default = true;
                } else {
                    return false;
                }
            }
        }
        has_default
    }

    /// Whether the item is break/continue of `loop_id` (Java
    /// `isLoopControl`).
    fn is_loop_control(item: &dyn GraphTargetItem, loop_id: i64) -> bool {
        item.as_any()
            .downcast_ref::<BreakItem>()
            .is_some_and(|br| br.loop_id == loop_id)
            || item
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some_and(|cnt| cnt.loop_id == loop_id)
    }

    /// Fixes switch ends (Java `fixSwitchEnd`): drops empty
    /// default clauses and trailing case breaks.
    #[allow(
        clippy::cognitive_complexity,
        reason = "Java fixSwitchEnd phases kept sequential"
    )]
    pub fn fix_switch_end(&mut self, sw: &mut SwitchItem) {
        let loop_id = sw.loop_ref().borrow().id;

        // Remove empty default clauses (Java breaks after the
        // first removal).
        let mut j = 0;
        while j < sw.case_values.len() {
            let mut removed_default = false;
            if sw.case_values[j]
                .as_any()
                .downcast_ref::<DefaultItem>()
                .is_some()
            {
                let m = sw.values_mapping[j];
                if sw.case_commands[usize::try_from(m).unwrap_or(0)].len() == 1
                    && let Some(br) = sw.case_commands[usize::try_from(m).unwrap_or(0)][0]
                        .as_any()
                        .downcast_ref::<BreakItem>()
                    && br.loop_id == loop_id
                {
                    let br_dialect = br.base().dialect.clone();
                    sw.case_values.remove(j);
                    sw.values_mapping.remove(j);
                    removed_default = true;
                    let has_other = sw.values_mapping.contains(&m);
                    if !has_other {
                        sw.case_commands.remove(usize::try_from(m).unwrap_or(0));
                        for vm in &mut sw.values_mapping {
                            if *vm > m {
                                *vm -= 1;
                            }
                        }
                        if j > 0 {
                            let mp = usize::try_from(sw.values_mapping[j - 1]).unwrap_or(0);
                            let last_is_control = sw.case_commands[mp].last().is_some_and(|last| {
                                last.as_any().downcast_ref::<BreakItem>().is_some()
                                    || last.as_any().downcast_ref::<ContinueItem>().is_some()
                                    || is_exit_item(last.as_ref())
                            });
                            if !last_is_control {
                                sw.case_commands[mp].push(Box::new(BreakItem::new(
                                    br_dialect, None, None, loop_id,
                                )));
                            }
                        }
                    }
                }
            }
            if removed_default {
                break;
            }
            j += 1;
        }

        // If the last is default-empty and alone, remove it.
        if let Some(lastc) = sw.case_commands.last_mut()
            && let Some(br) = lastc
                .last()
                .and_then(|last| last.as_any().downcast_ref::<BreakItem>())
            && br.loop_id == loop_id
        {
            lastc.pop();
        }
        if sw.case_commands.last().is_some_and(std::vec::Vec::is_empty) {
            let last_index = i32::try_from(sw.case_commands.len() - 1).unwrap_or(i32::MAX);
            let mut default_index: Option<usize> = None;
            for (idx, mapped) in sw.values_mapping.iter().enumerate() {
                if *mapped == last_index
                    && sw.case_values[idx]
                        .as_any()
                        .downcast_ref::<DefaultItem>()
                        .is_some()
                {
                    default_index = Some(idx);
                    break;
                }
            }
            if let Some(default_index) = default_index {
                let cnt2 = sw
                    .values_mapping
                    .iter()
                    .filter(|mapped| **mapped == last_index)
                    .count();
                sw.case_values.remove(default_index);
                sw.values_mapping.remove(default_index);
                if cnt2 == 1 {
                    sw.case_commands.pop();
                }
            }
        }

        // Remove last break from the last section.
        if let Some(lastc) = sw.case_commands.last_mut()
            && let Some(br) = lastc
                .last()
                .and_then(|last| last.as_any().downcast_ref::<BreakItem>())
            && br.loop_id == loop_id
        {
            lastc.pop();
        }
    }
}

fn is_continue_or_exit(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<ContinueItem>().is_some() || is_exit_item(item)
}
