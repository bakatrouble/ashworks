// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared conditional tail structuring of `Graph` (split
//! of `Graph.java`): `structureSharedConditionalTails` and
//! its nested form, `canMoveConditionalTail`,
//! `canStructureNestedTail`, `replaceTailJumps`,
//! `hasLabelEntry`, `isUnconditionalTransfer`, and
//! `removeUnreachableCommands`.
//!
//! Java identity (`==`, identity visited sets) becomes
//! boxed-item allocation addresses (`ptr::from_ref` as
//! `usize`) while the tree is unmoved during a walk.
//! Items moved into new loop bodies are cloned boxes where
//! Java shares references (crate-wide idiom). After a
//! successful one-loop restructure the walk stops for that
//! item (Java continues its side loop on the detached
//! branch object — documented deviation).

use crate::graph::block::{block_subs_mut, block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::{Loop, LoopRef};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;

/// Allocation identity of a boxed item (Java `==`).
fn item_addr(item: &dyn GraphTargetItem) -> usize {
    std::ptr::from_ref(item).cast::<()>() as usize
}

/// Collects live addresses of gotos to `label_name` in a
/// subtree (Java identity set for `replaceTailJumps`).
fn collect_jump_addrs(items: &[Box<dyn GraphTargetItem>], label_name: &str, out: &mut Vec<usize>) {
    for item in items {
        if let Some(goto) = item.as_any().downcast_ref::<GotoItem>() {
            if goto.label_name.as_deref() == Some(label_name) {
                out.push(item_addr(item.as_ref()));
            }
            continue;
        }
        if is_block_item(item.as_ref())
            && let Some(subs) = block_subs_ref(item.as_ref())
        {
            for sub in subs {
                collect_jump_addrs(sub, label_name, out);
            }
        }
    }
}

impl Graph {
    /// Structures shared conditional tails (Java
    /// `structureSharedConditionalTails`).
    pub fn structure_shared_conditional_tails(
        &mut self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        root: &[Box<dyn GraphTargetItem>],
        loops: &mut Vec<LoopRef>,
    ) {
        let mut i = 0;
        while i < commands.len() {
            if is_block_item(commands[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut commands[i])
            {
                for sub in subs {
                    self.structure_shared_conditional_tails(sub, root, loops);
                }
            }
            if commands[i].as_any().downcast_ref::<IfItem>().is_none() {
                i += 1;
                continue;
            }
            if self.structure_nested_conditional_tail(commands, i, root, loops) {
                i += 1;
                continue;
            }
            self.structure_one_loop_tail(commands, i, root, loops);
            i += 1;
        }
    }

    /// Nested form (Java `structureNestedConditionalTail`):
    /// moves a nested conditional join out of its branch.
    #[allow(
        clippy::expect_used,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "Java structureNestedConditionalTail kept sequential"
    )]
    fn structure_nested_conditional_tail(
        &mut self,
        commands: &mut [Box<dyn GraphTargetItem>],
        index: usize,
        root: &[Box<dyn GraphTargetItem>],
        loops: &mut Vec<LoopRef>,
    ) -> bool {
        for side in 0..2 {
            // Gate-skip rule (Java): when the other side is a
            // single if with an empty branch, keep the simpler
            // one-loop form.
            let skip_side = {
                let Some(branch) = commands[index].as_any().downcast_ref::<IfItem>() else {
                    return false;
                };
                let other = if side == 0 {
                    &branch.on_false
                } else {
                    &branch.on_true
                };
                other.len() == 1
                    && other[0]
                        .as_any()
                        .downcast_ref::<IfItem>()
                        .is_some_and(|gate| gate.on_true.is_empty() || gate.on_false.is_empty())
            };
            if skip_side {
                continue;
            }
            let label_positions: Vec<usize> = {
                let Some(branch) = commands[index].as_any().downcast_ref::<IfItem>() else {
                    return false;
                };
                let target = if side == 0 {
                    &branch.on_true
                } else {
                    &branch.on_false
                };
                target
                    .iter()
                    .enumerate()
                    .filter_map(|(j, item)| {
                        (j + 1 < target.len()
                            && item.as_any().downcast_ref::<LabelItem>().is_some())
                        .then_some(j)
                    })
                    .collect()
            };
            for j in label_positions {
                let (label_name, prefix) = {
                    let Some(branch) = commands[index].as_any().downcast_ref::<IfItem>() else {
                        return false;
                    };
                    let target = if side == 0 {
                        &branch.on_true
                    } else {
                        &branch.on_false
                    };
                    let other = if side == 0 {
                        &branch.on_false
                    } else {
                        &branch.on_true
                    };
                    let Some(label) = target[j].as_any().downcast_ref::<LabelItem>() else {
                        continue;
                    };
                    let mut prefix: Vec<Box<dyn GraphTargetItem>> =
                        target[..j].iter().map(|item| item.clone_box()).collect();
                    prefix.extend(other.iter().map(|item| item.clone_box()));
                    (label.label_name.clone(), prefix)
                };
                if Self::can_structure_nested_tail(root, &label_name, &prefix).is_none() {
                    continue;
                }
                // Live jump addresses for replaceTailJumps
                // (the check above ran over clones/snapshot).
                let mut jumps: Vec<usize> = Vec::new();
                {
                    let Some(branch) = commands[index].as_any().downcast_ref::<IfItem>() else {
                        return false;
                    };
                    let target = if side == 0 {
                        &branch.on_true
                    } else {
                        &branch.on_false
                    };
                    let other = if side == 0 {
                        &branch.on_false
                    } else {
                        &branch.on_true
                    };
                    collect_jump_addrs(&target[..j], &label_name, &mut jumps);
                    collect_jump_addrs(other, &label_name, &mut jumps);
                }
                let skip_loop =
                    Loop::new(i64::try_from(loops.len()).unwrap_or(i64::MAX), None, None);
                skip_loop.borrow_mut().phase = 2;
                loops.push(skip_loop.clone());
                let join_loop =
                    Loop::new(i64::try_from(loops.len()).unwrap_or(i64::MAX), None, None);
                join_loop.borrow_mut().phase = 2;
                loops.push(join_loop.clone());
                let (skip_id, join_id) = (skip_loop.borrow().id, join_loop.borrow().id);

                let suffix: Vec<Box<dyn GraphTargetItem>> = {
                    let branch = commands[index]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    let target = if side == 0 {
                        &mut branch.on_true
                    } else {
                        &mut branch.on_false
                    };
                    let suffix: Vec<Box<dyn GraphTargetItem>> = target[j + 1..]
                        .iter()
                        .map(|item| item.clone_box())
                        .collect();
                    target.truncate(j);
                    suffix
                };
                {
                    let branch = commands[index]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    let on_true = std::mem::take(&mut branch.on_true);
                    let on_false = std::mem::take(&mut branch.on_false);
                    let mut on_true = on_true;
                    let mut on_false = on_false;
                    Self::replace_tail_jumps(&mut on_true, &jumps, join_id, self);
                    Self::replace_tail_jumps(&mut on_false, &jumps, join_id, self);
                    branch.on_true = on_true;
                    branch.on_false = on_false;
                    let other = if side == 0 {
                        &mut branch.on_false
                    } else {
                        &mut branch.on_true
                    };
                    let needs_break = other.is_empty()
                        || !Self::is_unconditional_transfer(
                            other.last().expect("checked").as_ref(),
                        );
                    if needs_break {
                        other.push(Box::new(BreakItem::new(
                            self.dialect.clone(),
                            None,
                            None,
                            skip_id,
                        )));
                    }
                }
                let branch_clone = commands[index].clone_box();
                let mut prefix_commands: Vec<Box<dyn GraphTargetItem>> = vec![
                    branch_clone,
                    Box::new(BreakItem::new(self.dialect.clone(), None, None, join_id)),
                ];
                let join_item = UniversalLoopItem::new(
                    self.dialect.clone(),
                    commands[index].get_src(),
                    commands[index].get_line_start_item(),
                    join_loop,
                    Some(std::mem::take(&mut prefix_commands)),
                );
                let mut body: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(join_item)];
                body.extend(suffix);
                if !Self::is_unconditional_transfer(body.last().expect("checked").as_ref()) {
                    body.push(Box::new(BreakItem::new(
                        self.dialect.clone(),
                        None,
                        None,
                        skip_id,
                    )));
                }
                commands[index] = Box::new(UniversalLoopItem::new(
                    self.dialect.clone(),
                    commands[index].get_src(),
                    commands[index].get_line_start_item(),
                    skip_loop,
                    Some(body),
                ));
                return true;
            }
        }
        false
    }
}
