// SPDX-License-Identifier: LGPL-3.0-or-later
//! Goto processing of `Graph` (split of `Graph.java`):
//! `expandGotos`, `processIfGotos`, `processIfGotos2`,
//! `containsCommandList`, `processScriptEnd`.
//!
//! Java holds live list references across the tree and
//! moves items between them; here lists are addressed by
//! path from the root list (flat `[item, sub, item, sub,
//! ...]` steps) and navigated per operation, which is
//! equivalent while the tree shape is stable between
//! operations. `allGotos` removal matches by label name
//! (Java removes by identity; the port's goto records are
//! clones — documented approximation).

use std::collections::HashSet;

use crate::graph::block::{block_subs_mut, block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::loop_item::as_loop_item;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::switch_item::SwitchItem;

/// Path from the root list to a nested list: flat
/// `[item_index, sub_index, ...]` steps.
type ListPath = Vec<usize>;

#[allow(clippy::expect_used, reason = "paths only built over block items")]
fn list_ref_at<'a>(
    root: &'a Vec<Box<dyn GraphTargetItem>>,
    path: &[usize],
) -> &'a Vec<Box<dyn GraphTargetItem>> {
    let mut current = root;
    let steps = path.chunks(2);
    for step in steps {
        let subs = block_subs_ref(current[step[0]].as_ref()).expect("block path");
        current = subs[step[1]];
    }
    current
}

#[allow(clippy::expect_used, reason = "paths only built over block items")]
fn list_mut_at<'a>(
    root: &'a mut Vec<Box<dyn GraphTargetItem>>,
    path: &[usize],
) -> &'a mut Vec<Box<dyn GraphTargetItem>> {
    let mut current = root;
    let steps = path.chunks(2);
    for step in steps {
        let item_index = step[0];
        let sub_index = step[1];
        let subs = block_subs_mut(&mut current[item_index]).expect("block path");
        current = subs.into_iter().nth(sub_index).expect("sub path");
    }
    current
}

impl Graph {
    /// Expands gotos (Java `expandGotos`).
    #[allow(
        clippy::collapsible_if,
        reason = "Java nested goto checks kept sequential"
    )]
    pub fn expand_gotos(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>) {
        #[allow(
            clippy::manual_pop_if,
            reason = "Java removes the trailing goto in place"
        )]
        if let Some(mut goto) = list.pop_if(|last| {
            last.as_any()
                .downcast_ref::<GotoItem>()
                .is_some_and(|gi| gi.target_commands.is_some())
        }) {
            if let Some(gi) = goto.as_any_mut().downcast_mut::<GotoItem>() {
                if let Some(label_name) = gi.label_name.clone() {
                    let label = LabelItem::new(
                        self.dialect.clone(),
                        None,
                        gi.get_line_start_item(),
                        label_name,
                    );
                    list.push(Box::new(label));
                }
                if let Some(targets) = gi.target_commands.take() {
                    list.extend(targets);
                }
            }
        }
        let mut i = 0;
        while i < list.len() {
            if is_block_item(list[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut list[i])
            {
                for sub in subs {
                    self.expand_gotos(sub);
                }
            }
            i += 1;
        }
    }

    /// Processes if-gotos (Java `processIfGotos2` entry):
    /// pulls label targets out of already-processed blocks
    /// to just after their gotos.
    pub fn process_if_gotos2(
        &mut self,
        already_processed_blocks: &mut Vec<ListPath>,
        all_gotos: &mut Vec<GotoItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        root_list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        // `list` is the root list at the entry call
        // (Java passes the same list twice).
        let _ = list;
        Self::process_if_gotos2_at(root_list, &[], already_processed_blocks, all_gotos);
    }

    fn process_if_gotos2_at(
        root: &mut Vec<Box<dyn GraphTargetItem>>,
        path: &[usize],
        already_processed_blocks: &mut Vec<ListPath>,
        all_gotos: &mut Vec<GotoItem>,
    ) {
        let _ = all_gotos;
        let mut i = 0;
        loop {
            let current_len = list_mut_at(root, path).len();
            if i >= current_len {
                break;
            }
            // Recurse into block subs first (Java order).
            let sub_count = {
                let current = list_mut_at(root, path);
                if is_block_item(current[i].as_ref()) {
                    block_subs_mut(&mut current[i]).map_or(0, |subs| subs.len())
                } else {
                    0
                }
            };
            for sub_idx in 0..sub_count {
                let mut child_path = path.to_vec();
                child_path.push(i);
                child_path.push(sub_idx);
                Self::process_if_gotos2_at(root, &child_path, already_processed_blocks, all_gotos);
            }
            // Goto handling (re-read item: recursion may
            // have shifted this list's contents).
            let goto_label = {
                let current = list_mut_at(root, path);
                if i >= current.len() {
                    break;
                }
                current[i]
                    .as_any()
                    .downcast_ref::<GotoItem>()
                    .map(|gi| gi.label_name.clone())
            };
            let Some(goto_label) = goto_label else {
                i += 1;
                continue;
            };
            let already_snapshot = already_processed_blocks.clone();
            for blk_path in &already_snapshot {
                let label_index = {
                    let blk = list_ref_at(root, blk_path);
                    blk.iter().position(|item| {
                        item.as_any()
                            .downcast_ref::<LabelItem>()
                            .is_some_and(|label| Some(&label.label_name) == goto_label.as_ref())
                    })
                };
                let Some(label_index) = label_index else {
                    continue;
                };
                let blk_last_is_exit = list_ref_at(root, blk_path).last().is_some_and(|last| {
                    crate::graph::model::exit_item::is_exit_item(last.as_ref())
                });
                if blk_last_is_exit
                    && !Self::contains_command_list(root, blk_path, label_index, path)
                {
                    // Move blk[label_index..] into this list
                    // after the goto, then the goto into blk.
                    let moved: Vec<Box<dyn GraphTargetItem>> = {
                        let blk = list_mut_at(root, blk_path);
                        blk.drain(label_index..).collect()
                    };
                    {
                        let current = list_mut_at(root, path);
                        for (offset, item) in moved.into_iter().enumerate() {
                            current.insert(i + 1 + offset, item);
                        }
                    }
                    let goto_box = {
                        let current = list_mut_at(root, path);
                        current.remove(i)
                    };
                    {
                        let blk = list_mut_at(root, blk_path);
                        blk.insert(label_index, goto_box);
                    }
                }
                break;
            }
            i += 1;
        }
        already_processed_blocks.push(path.to_vec());
    }

    /// Whether `target` list is reachable from `commands`
    /// at/after `start_index` (Java `containsCommandList`):
    /// identity is path equality.
    #[must_use]
    #[allow(clippy::needless_range_loop, reason = "sublist paths built by index")]
    pub fn contains_command_list(
        root: &Vec<Box<dyn GraphTargetItem>>,
        start_path: &[usize],
        start_index: usize,
        target_path: &[usize],
    ) -> bool {
        let mut visited: HashSet<ListPath> = HashSet::new();
        let mut pending: Vec<ListPath> = vec![start_path.to_vec()];
        while let Some(current_path) = pending.pop() {
            if current_path == target_path {
                return true;
            }
            if !visited.insert(current_path.clone()) {
                continue;
            }
            let from = if current_path == start_path {
                start_index
            } else {
                0
            };
            let current = list_ref_at(root, &current_path);
            for idx in from..current.len() {
                if is_block_item(current[idx].as_ref())
                    && let Some(subs) = block_subs_ref(current[idx].as_ref())
                {
                    for sub_idx in 0..subs.len() {
                        let mut sub_path = current_path.clone();
                        sub_path.push(idx);
                        sub_path.push(sub_idx);
                        pending.push(sub_path);
                    }
                }
            }
        }
        false
    }

    /// Processes if-gotos (Java `processIfGotos`): merges
    /// branch gotos to the same label into one goto after
    /// the if.
    #[allow(clippy::expect_used, reason = "Java dereferences checked if branches")]
    pub fn process_if_gotos(
        all_gotos: &mut Vec<GotoItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        let mut i = 0;
        while i < list.len() {
            if is_block_item(list[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut list[i])
            {
                for sub in subs {
                    Self::process_if_gotos(all_gotos, sub);
                }
            }
            if list[i].as_any().downcast_ref::<IfItem>().is_none() {
                i += 1;
                continue;
            }
            // Phase 1 (Java, literal): both branches end in
            // gotos -> drop everything after the if.
            let both_end_goto = {
                let ifi = list[i].as_any().downcast_ref::<IfItem>().expect("checked");
                ends_with_goto(&ifi.on_true) && ends_with_goto(&ifi.on_false)
            };
            if both_end_goto {
                while list.len() > i + 1 {
                    list.remove(i + 1);
                }
            }
            // Phase 2: merge same-label branch gotos.
            if both_end_goto {
                let (label_true, label_false, merged) = {
                    let ifi = list[i].as_any().downcast_ref::<IfItem>().expect("checked");
                    let goto_true = ifi.on_true.last().expect("checked");
                    let goto_false = ifi.on_false.last().expect("checked");
                    let gt = goto_true
                        .as_any()
                        .downcast_ref::<GotoItem>()
                        .expect("checked");
                    let gf = goto_false
                        .as_any()
                        .downcast_ref::<GotoItem>()
                        .expect("checked");
                    let merged = if gt.target_commands.is_some() {
                        goto_true.clone_box()
                    } else {
                        goto_false.clone_box()
                    };
                    (gt.label_name.clone(), gf.label_name.clone(), merged)
                };
                if label_true.is_some() && label_true == label_false {
                    let ifi = list[i]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    ifi.on_true.pop();
                    ifi.on_false.pop();
                    list.insert(i + 1, merged);
                    if let Some(label) = &label_true
                        && let Some(pos) = all_gotos
                            .iter()
                            .position(|goto| goto.label_name.as_ref() == Some(label))
                    {
                        all_gotos.remove(pos);
                    }
                }
            }
            // Phase 3: single-branch goto followed by the
            // same goto after the if.
            let phase3 = {
                let ifi = list[i].as_any().downcast_ref::<IfItem>().expect("checked");
                !ifi.on_true.is_empty() && ifi.on_false.is_empty() && ends_with_goto(&ifi.on_true)
            };
            if phase3 && i + 1 < list.len() {
                let next_label = list[i + 1]
                    .as_any()
                    .downcast_ref::<GotoItem>()
                    .and_then(|gi| gi.label_name.clone());
                if let Some(next_label) = next_label {
                    let ifi = list[i]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    let branch_label = ifi.on_true.last().and_then(|last| {
                        last.as_any()
                            .downcast_ref::<GotoItem>()
                            .and_then(|gi| gi.label_name.clone())
                    });
                    if branch_label.as_ref() == Some(&next_label) {
                        ifi.on_true.pop();
                    }
                }
            }
            i += 1;
        }
    }

    /// Removes trailing script ends (Java `processScriptEnd`).
    pub fn process_script_end(ret: &mut Vec<Box<dyn GraphTargetItem>>) {
        if ret
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            ret.pop();
            Self::process_script_end(ret);
            return;
        }
        let last_is_block = ret.last().is_some_and(|last| is_block_item(last.as_ref()));
        if !last_is_block {
            return;
        }
        let last_idx = ret.len() - 1;
        if ret[last_idx]
            .as_any()
            .downcast_ref::<SwitchItem>()
            .is_some()
        {
            return;
        }
        if as_loop_item(ret[last_idx].as_ref()).is_some() {
            return;
        }
        if let Some(subs) = block_subs_mut(&mut ret[last_idx]) {
            for sub in subs {
                Self::process_script_end(sub);
            }
        }
    }
}

fn ends_with_goto(list: &[Box<dyn GraphTargetItem>]) -> bool {
    list.last()
        .is_some_and(|last| last.as_any().downcast_ref::<GotoItem>().is_some())
}
