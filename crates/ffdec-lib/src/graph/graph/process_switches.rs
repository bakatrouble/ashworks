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

use super::process_one_switch::process_one_switch_ids;
use crate::graph::graph::GraphContext;
use crate::graph::item_arena::ensure_unit;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::switch_item::SwitchItem;

pub fn process_switches(graph: &mut GraphContext, list: &mut Vec<ItemId>) {
    process_switches_with_loop(graph, list, -1);
}

pub fn process_switches_with_loop(
    graph: &mut GraphContext,
    list: &mut Vec<ItemId>,
    last_loop_id: i64,
) {
    let (_unit, _unit_guard) = ensure_unit();
    process_switches_with_loop_ids(graph, list, last_loop_id);
}

fn process_switches_with_loop_ids(
    graph: &mut GraphContext,
    list: &mut Vec<ItemId>,
    last_loop_id: i64,
) {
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
            process_one_switch_ids(graph, sw_id, list, i, last_loop_id);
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
                process_switches_with_loop_ids(graph, &mut on_true, last_loop_id);
                process_switches_with_loop_ids(graph, &mut on_false, last_loop_id);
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

pub fn base_process_other(
    _graph: &mut GraphContext,
    _list: &mut Vec<crate::ir::Stmt>,
    _last_loop_id: i64,
) {
}

#[must_use]
pub fn base_supports_labeled_breaks_and_continues(_graph: &GraphContext) -> bool {
    true
}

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

pub(super) fn is_loop_control(item: ItemId, loop_id: i64) -> bool {
    with_item(item, |item| {
        item.as_any()
            .downcast_ref::<BreakItem>()
            .is_some_and(|br| br.loop_id == loop_id)
            || item
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some_and(|cnt| cnt.loop_id == loop_id)
    })
    .unwrap_or_default()
}

pub(super) fn is_continue_or_exit(item: ItemId) -> bool {
    with_item(item, |item| {
        item.as_any().downcast_ref::<ContinueItem>().is_some()
    })
    .unwrap_or_default()
        || is_exit_item(item)
}
