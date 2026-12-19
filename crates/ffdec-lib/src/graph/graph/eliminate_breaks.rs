// SPDX-License-Identifier: LGPL-3.0-or-later
//! Redundant break/continue elimination of `Graph` (split
//! of `Graph.java`): `removeTrailingContinues` and
//! `eliminateRedundantLabeledBreaks`, called from
//! `finalProcessAfter` at level 0.

use std::collections::HashSet;

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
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
    #[expect(clippy::needless_range_loop, reason = "index mutations into subs")]
    pub fn remove_trailing_continues(list: &mut [Box<dyn GraphTargetItem>]) {
        for idx in 0..list.len() {
            if is_block_item(list[idx].as_ref())
                && let Some(subs) = block_subs_mut(&mut list[idx])
            {
                for sub in subs {
                    Self::remove_trailing_continues(sub);
                }
            }
            let Some(loop_info) = as_loop_item(list[idx].as_ref())
                .map(|li| (li.loop_ref().borrow().id, li.has_base_body()))
            else {
                continue;
            };
            let (loop_id, has_body) = loop_info;
            if !has_body {
                continue;
            }
            // Mutate the concrete body list (Java live list).
            if let Some(whi) = list[idx].as_any_mut().downcast_mut::<WhileItem>() {
                if let Some(body) = whi.commands.as_mut()
                    && body.last().is_some_and(|last| {
                        last.as_any()
                            .downcast_ref::<ContinueItem>()
                            .is_some_and(|cont| cont.loop_id == loop_id)
                    })
                {
                    body.pop();
                }
            } else if let Some(universal) =
                list[idx].as_any_mut().downcast_mut::<UniversalLoopItem>()
            {
                let mut body = universal.take_commands();
                if body.last().is_some_and(|last| {
                    last.as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some_and(|cont| cont.loop_id == loop_id)
                }) {
                    body.pop();
                }
                universal.set_commands(body);
            } else if let Some(dowhile) = list[idx].as_any_mut().downcast_mut::<DoWhileItem>() {
                if let Some(body) = dowhile.commands.as_mut()
                    && body.last().is_some_and(|last| {
                        last.as_any()
                            .downcast_ref::<ContinueItem>()
                            .is_some_and(|cont| cont.loop_id == loop_id)
                    })
                {
                    body.pop();
                }
            } else if let Some(fori) = list[idx].as_any_mut().downcast_mut::<ForItem>()
                && let Some(body) = fori.commands.as_mut()
                && body.last().is_some_and(|last| {
                    last.as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some_and(|cont| cont.loop_id == loop_id)
                })
            {
                body.pop();
            }
        }
    }

    /// Eliminates redundant labeled breaks (Java
    /// `eliminateRedundantLabeledBreaks`).
    #[expect(
        clippy::needless_range_loop,
        clippy::expect_used,
        reason = "reverse index walk mutates breaks in place"
    )]
    pub fn eliminate_redundant_labeled_breaks(
        commands: &mut [Box<dyn GraphTargetItem>],
        end_targets: &HashSet<i64>,
        loop_id: Option<i64>,
        exit_targets: &HashSet<i64>,
        graph: &mut Graph,
    ) {
        let mut continuation_targets: HashSet<i64> = end_targets.clone();
        let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
        while index >= 0 {
            let i = usize::try_from(index).unwrap_or(0);
            if let Some(br) = commands[i].as_any_mut().downcast_mut::<BreakItem>() {
                if let Some(current_loop_id) = loop_id
                    && exit_targets.contains(&br.loop_id)
                {
                    br.loop_id = current_loop_id;
                }
                let break_loop_id = br.loop_id;
                continuation_targets = HashSet::from([break_loop_id]);
                if loop_id == Some(break_loop_id) {
                    continuation_targets.extend(exit_targets.iter().copied());
                }
                index -= 1;
                continue;
            }
            if let Some(switch_item) = commands[i].as_any_mut().downcast_mut::<SwitchItem>() {
                let switch_loop_id = switch_item.loop_ref().borrow().id;
                let switch_exit_targets = continuation_targets.clone();
                let case_count = switch_item.case_commands.len();
                for c in 0..case_count {
                    let mut case_end_targets = HashSet::new();
                    if c + 1 == case_count {
                        case_end_targets.insert(switch_loop_id);
                        case_end_targets.extend(switch_exit_targets.iter().copied());
                    }
                    let mut case_commands = std::mem::take(&mut switch_item.case_commands[c]);
                    Self::eliminate_redundant_labeled_breaks(
                        &mut case_commands,
                        &case_end_targets,
                        Some(switch_loop_id),
                        &switch_exit_targets,
                        graph,
                    );
                    switch_item.case_commands[c] = case_commands;
                }
                graph.fix_switch_end(switch_item);
            } else if let Some(ifi) = commands[i].as_any_mut().downcast_mut::<IfItem>() {
                let on_true = std::mem::take(&mut ifi.on_true);
                let on_false = std::mem::take(&mut ifi.on_false);
                let mut on_true = on_true;
                let mut on_false = on_false;
                Self::eliminate_redundant_labeled_breaks(
                    &mut on_true,
                    &continuation_targets,
                    loop_id,
                    exit_targets,
                    graph,
                );
                Self::eliminate_redundant_labeled_breaks(
                    &mut on_false,
                    &continuation_targets,
                    loop_id,
                    exit_targets,
                    graph,
                );
                let ifi = commands[i]
                    .as_any_mut()
                    .downcast_mut::<IfItem>()
                    .expect("checked");
                ifi.on_true = on_true;
                ifi.on_false = on_false;
            } else if is_block_item(commands[i].as_ref()) {
                let nested_loop_id =
                    as_loop_item(commands[i].as_ref()).map(|li| li.loop_ref().borrow().id);
                if let Some(subs) = block_subs_mut(&mut commands[i]) {
                    for sub in subs {
                        Self::eliminate_redundant_labeled_breaks(
                            sub,
                            &HashSet::new(),
                            nested_loop_id,
                            &HashSet::new(),
                            graph,
                        );
                    }
                }
            }
            continuation_targets = HashSet::new();
            index -= 1;
        }
    }
}
