// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch processing of `Graph` (split of `Graph.java`):
//! `processSwitches`, `processOther`, and the
//! labeled-break support hooks. (`fixSwitchEnd` lives in
//! `fix_switch_end.rs`.)
//!
//! The switch item is taken out of the list while processing
//! (its fields are mutated and following commands may move
//! into a case); indices are adjusted so the resulting order
//! matches Java's in-place list edits.

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, current_arena, ids_from_boxes, ids_to_boxes};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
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
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(list));
        self.process_switches_with_loop_ids(&mut ids, last_loop_id);
        *list = ids_to_boxes(&ids);
    }

    fn process_switches_with_loop_ids(&mut self, list: &mut Vec<ItemId>, last_loop_id: i64) {
        let Some(arena) = current_arena() else {
            return;
        };
        let mut i = 0;
        while i < list.len() {
            let id = list[i];
            let is_switch = arena
                .borrow()
                .get(id)
                .as_any()
                .downcast_ref::<SwitchItem>()
                .is_some();
            if is_switch {
                let sw_id = list.remove(i);
                self.process_one_switch_ids(sw_id, list, i, last_loop_id);
                list.insert(i, sw_id);
            } else {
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
                    self.process_switches_with_loop_ids(&mut on_true, last_loop_id);
                    self.process_switches_with_loop_ids(&mut on_false, last_loop_id);
                    let mut arena = arena.borrow_mut();
                    if let Some(ifi) = arena.get_mut(id).as_any_mut().downcast_mut::<IfItem>() {
                        ifi.on_true = on_true;
                        ifi.on_false = on_false;
                    }
                }
            }
            i += 1;
        }
    }

    pub fn base_process_other(&mut self, _list: &mut Vec<crate::ir::Stmt>, _last_loop_id: i64) {}

    /// Whether labeled breaks/continues are supported (Java
    /// `supportsLabeledBreaksAndContinues` hook; base true).
    #[must_use]
    pub fn base_supports_labeled_breaks_and_continues(&self) -> bool {
        true
    }

    /// Whether the mapped cases of an index are only the
    /// default (Java `isDefaultOnlyCase`).
    pub(super) fn is_default_only_case_ids(switch_id: ItemId, commands_index: i32) -> bool {
        let Some(arena) = current_arena() else {
            return false;
        };
        let arena = arena.borrow();
        let Some(switch_item) = arena.get(switch_id).as_any().downcast_ref::<SwitchItem>() else {
            return false;
        };
        let mut has_default = false;
        for (i, mapped) in switch_item.values_mapping.iter().enumerate() {
            if *mapped == commands_index {
                if arena
                    .get(switch_item.case_values[i])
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
    pub(super) fn is_loop_control(item: &dyn GraphTargetItem, loop_id: i64) -> bool {
        item.as_any()
            .downcast_ref::<BreakItem>()
            .is_some_and(|br| br.loop_id == loop_id)
            || item
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some_and(|cnt| cnt.loop_id == loop_id)
    }
}

pub(super) fn is_continue_or_exit(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<ContinueItem>().is_some() || is_exit_item(item)
}
