// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.finalProcess` / `finalProcessAfter`
//! (Java overrides): function-item hoisting at
//! level 0, tellTarget restructuring of
//! SetTarget/SetTarget2 runs, frame-loaded boolean
//! resolution, duplicated-comparison chain
//! resolution, enumerated-value removal and
//! unreachable-goto cleanup.
//!
//! Documented deviations: list-item identity in the
//! cached-temporary walks compares by allocation
//! address of the walked clones (Java identity over
//! the live tree); the frame-loaded else-branch
//! rebuilds the `IfFrameLoadedActionItem` instead
//! of mutating its body list in place.

use std::collections::HashSet;

use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::block::{block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;

use super::super::model::enumerated_value_action_item::EnumeratedValueActionItem;
use super::super::model::function_action_item::FunctionActionItem;
use super::ActionGraph;
use super::for_in::structure_for_in_loops;

type ItemList = Vec<Box<dyn GraphTargetItem>>;

/// Java `finalProcess` override.
pub(super) fn final_process_impl(
    state: &ActionGraph,
    graph: &mut Graph,
    parent: Option<&dyn GraphTargetItem>,
    list: &mut ItemList,
    level: i32,
    local_data: &mut FinalProcessLocalData,
    path: Option<&str>,
) {
    if level == 0 {
        let mut removed: ItemList = Vec::new();
        let mut index = list.len();
        while index > 0 {
            index -= 1;
            if list[index]
                .as_any()
                .downcast_ref::<ScriptEndItem>()
                .is_some()
            {
                continue;
            }
            if list[index]
                .as_any()
                .downcast_ref::<FunctionActionItem>()
                .is_some()
            {
                removed.insert(0, list.remove(index));
            } else {
                break;
            }
        }
        for (offset, item) in removed.into_iter().enumerate() {
            list.insert(offset, item);
        }
    }
    super::tell_target::tell_target_pass(list);
    super::frame_loaded::resolve_frame_loaded_boolean_branches(state, list);
    super::chains::resolve_duplicated_comparison_chains(list);
    structure_for_in_loops(state, list, local_data);
    let mut t = 0usize;
    while t < list.len() {
        let is_enumerated = {
            let item = &list[t];
            let inner: &dyn GraphTargetItem = match item.as_any().downcast_ref::<PushItem>() {
                Some(push) => push.value().unwrap_or(item.as_ref()),
                None => item.as_ref(),
            };
            inner
                .as_any()
                .downcast_ref::<EnumeratedValueActionItem>()
                .is_some()
        };
        if is_enumerated {
            list.remove(t);
        } else {
            t += 1;
        }
    }
    graph.base_final_process(parent, list, level, local_data, path);
    remove_unreachable_gotos_after_terminal_control(state, list);
}

/// Java `finalProcessAfter` override.
pub(super) fn final_process_after_impl(
    state: &ActionGraph,
    graph: &mut Graph,
    list: &mut ItemList,
    level: i32,
    local_data: &mut FinalProcessLocalData,
    path: Option<&str>,
) {
    graph.base_final_process_after(list, level, local_data, path);
    structure_for_in_loops(state, list, local_data);
    let mut used_labels: HashSet<String> = HashSet::new();
    collect_used_labels(list, &mut used_labels);
    let removed_labels = state.labels_of_removed_gotos();
    let mut index = list.len();
    while index > 0 {
        index -= 1;
        if let Some(label) = list[index]
            .as_any()
            .downcast_ref::<LabelItem>()
            .map(|item| item.label_name.clone())
            && removed_labels.contains(&label)
            && !used_labels.contains(&label)
        {
            list.remove(index);
        }
    }
}

fn remove_unreachable_gotos_after_terminal_control(state: &ActionGraph, list: &mut ItemList) {
    let mut i = 1usize;
    while i < list.len() {
        let previous_terminal = {
            let previous = &list[i - 1];
            previous.as_any().downcast_ref::<BreakItem>().is_some()
                || previous.as_any().downcast_ref::<ContinueItem>().is_some()
                || is_exit_item(previous.as_ref())
        };
        if previous_terminal && let Some(goto) = list[i].as_any().downcast_ref::<GotoItem>() {
            if let Some(label) = &goto.label_name {
                state.labels_of_removed_gotos().insert(label.clone());
            }
            list.remove(i);
            continue;
        }
        i += 1;
    }
}

fn collect_used_labels(list: &[Box<dyn GraphTargetItem>], used: &mut HashSet<String>) {
    for item in list {
        if let Some(goto) = item.as_any().downcast_ref::<GotoItem>()
            && let Some(label) = &goto.label_name
        {
            used.insert(label.clone());
        }
        if is_block_item(item.as_ref())
            && let Some(subs) = block_subs_ref(item.as_ref())
        {
            for sub in subs {
                collect_used_labels(sub, used);
            }
        }
    }
}
