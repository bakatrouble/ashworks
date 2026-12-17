// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tail-move checks of `Graph` (split of `Graph.java`):
//! `canMoveConditionalTail`, `canStructureNestedTail`,
//! `replaceTailJumps`, `hasLabelEntry`,
//! `isUnconditionalTransfer`, `removeUnreachableCommands`.
//!
//! Identity is boxed-item allocation address (see
//! `conditional_tails.rs`).

use std::collections::{HashSet, VecDeque};

use crate::graph::block::{block_subs_mut, block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;

fn item_addr(item: &dyn GraphTargetItem) -> usize {
    std::ptr::from_ref(item).cast::<()>() as usize
}

impl Graph {
    /// Whether the shared tail can move (Java
    /// `canMoveConditionalTail`).
    pub fn can_move_conditional_tail(
        root: &[Box<dyn GraphTargetItem>],
        branch: &dyn GraphTargetItem,
        label_addr: usize,
        label_name: &str,
        jump_addr: usize,
    ) -> bool {
        // Phase 1 over the root snapshot: structural counts
        // (Java identity of the unique jump is enforced by
        // the count plus the live branch walk below).
        let mut definitions = 0;
        let mut references = 0;
        let mut visited: HashSet<usize> = HashSet::new();
        let mut pending: VecDeque<&dyn GraphTargetItem> =
            root.iter().map(std::convert::AsRef::as_ref).collect();
        while let Some(item) = pending.pop_front() {
            let addr = item_addr(item);
            if !visited.insert(addr) {
                if is_block_item(item) {
                    return false;
                }
                continue;
            }
            if let Some(label) = item.as_any().downcast_ref::<LabelItem>()
                && label.label_name == label_name
            {
                definitions += 1;
            }
            if let Some(goto) = item.as_any().downcast_ref::<GotoItem>()
                && goto.label_name.as_deref() == Some(label_name)
            {
                if goto.target_commands.is_some() {
                    return false;
                }
                references += 1;
            }
            if is_block_item(item)
                && let Some(subs) = block_subs_ref(item)
            {
                for sub in subs {
                    pending.extend(sub.iter().map(std::convert::AsRef::as_ref));
                }
            }
        }
        if definitions != 1 || references != 1 {
            return false;
        }
        // Phase 2 over the live branch (Java): only nested
        // ifs, the label, and the jump may appear.
        visited.clear();
        let mut pending: VecDeque<&dyn GraphTargetItem> = VecDeque::from([branch]);
        while let Some(item) = pending.pop_front() {
            let addr = item_addr(item);
            if !visited.insert(addr) {
                continue;
            }
            let is_if = item.as_any().downcast_ref::<IfItem>().is_some();
            if item.as_any().downcast_ref::<BreakItem>().is_some()
                || item.as_any().downcast_ref::<ContinueItem>().is_some()
                || is_exit_item(item)
                || (item.as_any().downcast_ref::<LabelItem>().is_some() && addr != label_addr)
                || (item.as_any().downcast_ref::<GotoItem>().is_some() && addr != jump_addr)
                || (is_block_item(item) && !is_if && addr != jump_addr)
            {
                return false;
            }
            if let Some(ifi) = item.as_any().downcast_ref::<IfItem>() {
                pending.extend(ifi.on_true.iter().map(std::convert::AsRef::as_ref));
                pending.extend(ifi.on_false.iter().map(std::convert::AsRef::as_ref));
            }
        }
        true
    }

    /// Whether a nested tail can be structured (Java
    /// `canStructureNestedTail`).
    #[allow(
        clippy::cognitive_complexity,
        reason = "Java two-phase walk kept sequential"
    )]
    #[must_use]
    pub fn can_structure_nested_tail(
        root: &[Box<dyn GraphTargetItem>],
        label_name: &str,
        prefix: &[Box<dyn GraphTargetItem>],
    ) -> Option<usize> {
        let mut inner_loops: HashSet<i64> = HashSet::new();
        let mut visited: HashSet<usize> = HashSet::new();
        let mut pending: VecDeque<&dyn GraphTargetItem> =
            prefix.iter().map(std::convert::AsRef::as_ref).collect();
        let mut jump_count = 0;
        while let Some(item) = pending.pop_front() {
            let addr = item_addr(item);
            if !visited.insert(addr) {
                return None;
            }
            if let Some(goto) = item.as_any().downcast_ref::<GotoItem>() {
                if goto.target_commands.is_some() {
                    return None;
                }
                if goto.label_name.as_deref() == Some(label_name) {
                    jump_count += 1;
                }
                continue;
            }
            let is_break = item.as_any().downcast_ref::<BreakItem>();
            if item.as_any().downcast_ref::<LabelItem>().is_some()
                || item.as_any().downcast_ref::<ContinueItem>().is_some()
                || is_exit_item(item)
                || is_break.is_some_and(|br| !inner_loops.contains(&br.loop_id))
            {
                return None;
            }
            if is_block_item(item) {
                if let Some(universal) = item.as_any().downcast_ref::<UniversalLoopItem>() {
                    inner_loops.insert(universal.loop_ref().borrow().id);
                } else if item.as_any().downcast_ref::<IfItem>().is_none() {
                    return None;
                }
                if let Some(subs) = block_subs_ref(item) {
                    for sub in subs {
                        pending.extend(sub.iter().map(std::convert::AsRef::as_ref));
                    }
                }
            }
        }
        if jump_count == 0 {
            return None;
        }
        // Root snapshot walk: exactly one definition, and
        // every goto to the label is a counted jump.
        let mut definitions = 0;
        let mut root_gotos = 0;
        visited.clear();
        let mut pending: VecDeque<&dyn GraphTargetItem> =
            root.iter().map(std::convert::AsRef::as_ref).collect();
        while let Some(item) = pending.pop_front() {
            let addr = item_addr(item);
            if !visited.insert(addr) {
                let is_named_label = item
                    .as_any()
                    .downcast_ref::<LabelItem>()
                    .is_some_and(|label| label.label_name == label_name);
                let is_named_goto = item
                    .as_any()
                    .downcast_ref::<GotoItem>()
                    .is_some_and(|goto| goto.label_name.as_deref() == Some(label_name));
                if is_block_item(item) || is_named_label || is_named_goto {
                    return None;
                }
                continue;
            }
            if let Some(label) = item.as_any().downcast_ref::<LabelItem>()
                && label.label_name == label_name
            {
                definitions += 1;
            }
            if let Some(goto) = item.as_any().downcast_ref::<GotoItem>()
                && goto.label_name.as_deref() == Some(label_name)
            {
                root_gotos += 1;
            }
            if is_block_item(item)
                && let Some(subs) = block_subs_ref(item)
            {
                for sub in subs {
                    pending.extend(sub.iter().map(std::convert::AsRef::as_ref));
                }
            }
        }
        if definitions == 1 && root_gotos == jump_count {
            Some(jump_count)
        } else {
            None
        }
    }

    /// Replaces tail jumps with breaks (Java
    /// `replaceTailJumps`).
    #[allow(clippy::needless_range_loop, reason = "index replacement mirrors Java")]
    pub fn replace_tail_jumps(
        commands: &mut [Box<dyn GraphTargetItem>],
        jumps: &[usize],
        loop_id: i64,
        graph: &Graph,
    ) {
        for idx in 0..commands.len() {
            if jumps.contains(&item_addr(commands[idx].as_ref())) {
                let item = &commands[idx];
                commands[idx] = Box::new(BreakItem::new(
                    graph.dialect.clone(),
                    item.get_src(),
                    item.get_line_start_item(),
                    loop_id,
                ));
            } else if is_block_item(commands[idx].as_ref())
                && let Some(subs) = block_subs_mut(&mut commands[idx])
            {
                for sub in subs {
                    Self::replace_tail_jumps(sub, jumps, loop_id, graph);
                }
            }
        }
    }

    /// Whether the item subtree has a label entry (Java
    /// `hasLabelEntry`).
    pub fn has_label_entry(item: &dyn GraphTargetItem) -> bool {
        if item.as_any().downcast_ref::<LabelItem>().is_some() {
            return true;
        }
        if let Some(goto) = item.as_any().downcast_ref::<GotoItem>()
            && goto.target_commands.is_some()
            && goto.label_name.is_some()
        {
            return true;
        }
        if is_block_item(item)
            && let Some(subs) = block_subs_ref(item)
        {
            for sub in subs {
                for child in sub {
                    if Self::has_label_entry(child.as_ref()) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Whether the item unconditionally transfers control
    /// (Java `isUnconditionalTransfer`).
    #[allow(clippy::expect_used, reason = "lengths checked non-empty above")]
    pub fn is_unconditional_transfer(item: &dyn GraphTargetItem) -> bool {
        if item.as_any().downcast_ref::<BreakItem>().is_some()
            || item.as_any().downcast_ref::<ContinueItem>().is_some()
            || is_exit_item(item)
        {
            return true;
        }
        if let Some(goto) = item.as_any().downcast_ref::<GotoItem>() {
            return match &goto.target_commands {
                None => true,
                Some(target) => {
                    !target.is_empty()
                        && Self::is_unconditional_transfer(target.last().expect("checked").as_ref())
                }
            };
        }
        if let Some(ifi) = item.as_any().downcast_ref::<IfItem>() {
            return !ifi.on_true.is_empty()
                && !ifi.on_false.is_empty()
                && Self::is_unconditional_transfer(ifi.on_true.last().expect("checked").as_ref())
                && Self::is_unconditional_transfer(ifi.on_false.last().expect("checked").as_ref());
        }
        false
    }

    /// Removes commands after unconditional transfers,
    /// retaining label entries (Java
    /// `removeUnreachableCommands`).
    pub fn remove_unreachable_commands(commands: &mut Vec<Box<dyn GraphTargetItem>>) {
        let mut terminated = false;
        let mut i = 0;
        while i < commands.len() {
            if terminated && !Self::has_label_entry(commands[i].as_ref()) {
                commands.remove(i);
                continue;
            }
            if is_block_item(commands[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut commands[i])
            {
                for sub in subs {
                    Self::remove_unreachable_commands(sub);
                }
            }
            terminated = Self::is_unconditional_transfer(commands[i].as_ref());
            i += 1;
        }
    }
}
