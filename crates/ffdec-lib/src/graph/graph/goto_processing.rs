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

/// Resolves a list path, `None` when the path no longer
/// resolves. Paths are index snapshots (the port's
/// substitute for Java's live list references in
/// `Graph.processIfGotos2`): moves between lists shift
/// sibling indices, so a previously recorded path can
/// point past the end of its list or at a non-block item.
/// Java identity references cannot go stale; callers
/// treat `None` as "block unavailable" and skip it
/// instead of panicking index-out-of-bounds.
fn list_ref_at<'a>(
    root: &'a Vec<Box<dyn GraphTargetItem>>,
    path: &[usize],
) -> Option<&'a Vec<Box<dyn GraphTargetItem>>> {
    let mut current = root;
    for step in path.chunks(2) {
        let (item_index, sub_index) = (step.first().copied()?, step.get(1).copied()?);
        let item = current.get(item_index)?;
        let subs = block_subs_ref(item.as_ref())?;
        current = subs.get(sub_index)?;
    }
    Some(current)
}

/// Mutable [`list_ref_at`]: `None` on a stale path (see
/// there).
fn list_mut_at<'a>(
    root: &'a mut Vec<Box<dyn GraphTargetItem>>,
    path: &[usize],
) -> Option<&'a mut Vec<Box<dyn GraphTargetItem>>> {
    let mut current = root;
    for step in path.chunks(2) {
        let (item_index, sub_index) = (step.first().copied()?, step.get(1).copied()?);
        let item = current.get_mut(item_index)?;
        let subs = block_subs_mut(item)?;
        current = subs.into_iter().nth(sub_index)?;
    }
    Some(current)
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
        already_processed_blocks: &mut Vec<ListPath>,
        all_gotos: &mut Vec<GotoItem>,
        root_list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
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
            // A stale `path` (ancestor indices shifted by an
            // earlier move) ends this list's walk; Java's
            // live reference would still resolve, the port
            // skips the unreachable remainder instead of
            // panicking out-of-bounds.
            let Some(current_len) = list_mut_at(root, path).map(|list| list.len()) else {
                break;
            };
            if i >= current_len {
                break;
            }
            // Recurse into block subs first (Java order).
            let sub_count = {
                let Some(current) = list_mut_at(root, path) else {
                    break;
                };
                if current.get(i).is_some_and(|item| is_block_item(item.as_ref())) {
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
                let Some(current) = list_mut_at(root, path) else {
                    break;
                };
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
                // Stale recorded paths (earlier moves shifted
                // sibling indices) are skipped: Java's live
                // list reference still resolves and may hold
                // the label, the port degrades to leaving
                // this goto in place.
                let Some(blk) = list_ref_at(root, blk_path) else {
                    continue;
                };
                let label_index = blk.iter().position(|item| {
                    item.as_any()
                        .downcast_ref::<LabelItem>()
                        .is_some_and(|label| Some(&label.label_name) == goto_label.as_ref())
                });
                let Some(label_index) = label_index else {
                    continue;
                };
                let blk_last_is_exit = blk.last().is_some_and(|last| {
                    crate::graph::model::exit_item::is_exit_item(last.as_ref())
                });
                if blk_last_is_exit
                    && !Self::contains_command_list(root, blk_path, label_index, path)
                    && list_mut_at(root, path).is_some()
                {
                    // Move blk[label_index..] into this list
                    // after the goto, then the goto into blk.
                    // Both paths resolved above; re-resolve
                    // per step and bail out (restoring the
                    // drained items) if a step went stale.
                    let mut moved: Option<Vec<Box<dyn GraphTargetItem>>> = Some({
                        let Some(blk) = list_mut_at(root, blk_path) else {
                            break;
                        };
                        if label_index > blk.len() {
                            break;
                        }
                        blk.drain(label_index..).collect()
                    });
                    let mut goto_box: Option<Box<dyn GraphTargetItem>> = None;
                    {
                        if let Some(current) = list_mut_at(root, path)
                            && i < current.len()
                            && let Some(items) = moved.take()
                        {
                            for (offset, item) in items.into_iter().enumerate() {
                                current.insert(i + 1 + offset, item);
                            }
                            goto_box = Some(current.remove(i));
                        }
                    }
                    match goto_box {
                        Some(goto_box) => {
                            if let Some(blk) = list_mut_at(root, blk_path) {
                                let at = label_index.min(blk.len());
                                blk.insert(at, goto_box);
                            }
                        }
                        None => {
                            // Current list went stale (or the
                            // goto vanished): restore the
                            // drained items to blk.
                            if let Some(items) = moved
                                && let Some(blk) = list_mut_at(root, blk_path)
                            {
                                for (offset, item) in items.into_iter().enumerate() {
                                    let at = (label_index + offset).min(blk.len());
                                    blk.insert(at, item);
                                }
                            }
                            break;
                        }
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
            // Stale paths contribute no sublists (Java
            // identity traversal cannot go stale).
            let Some(current) = list_ref_at(root, &current_path) else {
                continue;
            };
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
