// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-loop conditional tail form (split of `Graph.java`):
//! the inline phase of `structureSharedConditionalTails`
//! that wraps a shared suffix in a single universal loop.
//!
//! Identity is boxed-item allocation address (see
//! `conditional_tails.rs` module doc).

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::{Loop, LoopRef};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;

fn item_addr(item: &dyn GraphTargetItem) -> usize {
    std::ptr::from_ref(item).cast::<()>() as usize
}

impl Graph {
    /// One-loop form (Java inline phase of
    /// `structureSharedConditionalTails`).
    #[allow(
        clippy::expect_used,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "Java dereferences checked shapes; one-loop tail kept sequential"
    )]
    pub(crate) fn structure_one_loop_tail(
        &mut self,
        commands: &mut [Box<dyn GraphTargetItem>],
        index: usize,
        root: &[Box<dyn GraphTargetItem>],
        loops: &mut Vec<LoopRef>,
    ) {
        for side in 0..2 {
            let (jump_on_true, jump_addr, jump_label) = {
                let Some(branch) = commands[index].as_any().downcast_ref::<IfItem>() else {
                    return;
                };
                let other = if side == 0 {
                    &branch.on_false
                } else {
                    &branch.on_true
                };
                if other.len() != 1 {
                    continue;
                }
                let Some(gate) = other[0].as_any().downcast_ref::<IfItem>() else {
                    continue;
                };
                let jump_on_true = gate.on_false.is_empty() && !gate.on_true.is_empty();
                let jump_on_false = gate.on_true.is_empty() && !gate.on_false.is_empty();
                if !jump_on_true && !jump_on_false {
                    continue;
                }
                let jumping: &Vec<Box<dyn GraphTargetItem>> = if jump_on_true {
                    &gate.on_true
                } else {
                    &gate.on_false
                };
                let Some(last) = jumping.last() else {
                    continue;
                };
                let Some(goto) = last.as_any().downcast_ref::<GotoItem>() else {
                    continue;
                };
                if goto.target_commands.is_some() {
                    continue;
                }
                (
                    jump_on_true,
                    item_addr(last.as_ref()),
                    goto.label_name.clone(),
                )
            };
            let label_positions: Vec<(usize, String)> = {
                let Some(branch) = commands[index].as_any().downcast_ref::<IfItem>() else {
                    return;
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
                        let label = item.as_any().downcast_ref::<LabelItem>()?;
                        (j + 1 < target.len()).then(|| (j, label.label_name.clone()))
                    })
                    .collect()
            };
            for (j, label_name) in label_positions {
                if jump_label.as_ref() != Some(&label_name) {
                    continue;
                }
                let label_addr = {
                    let branch = commands[index]
                        .as_any()
                        .downcast_ref::<IfItem>()
                        .expect("checked");
                    let target = if side == 0 {
                        &branch.on_true
                    } else {
                        &branch.on_false
                    };
                    item_addr(target[j].as_ref())
                };
                let branch_ref_ok = commands[index].as_any().downcast_ref::<IfItem>().is_some();
                if !branch_ref_ok
                    || !Self::can_move_conditional_tail(
                        root,
                        commands[index].as_ref(),
                        label_addr,
                        &label_name,
                        jump_addr,
                    )
                {
                    continue;
                }
                let new_loop =
                    Loop::new(i64::try_from(loops.len()).unwrap_or(i64::MAX), None, None);
                new_loop.borrow_mut().phase = 2;
                loops.push(new_loop.clone());
                let loop_id = new_loop.borrow().id;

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
                // Remove the jump from the gate branch and
                // place the skip break (Java).
                let (jump_src, jump_line_start) = {
                    let branch = commands[index]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    let other = if side == 0 {
                        &mut branch.on_false
                    } else {
                        &mut branch.on_true
                    };
                    let gate = other[0]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    let jumping = if jump_on_true {
                        &mut gate.on_true
                    } else {
                        &mut gate.on_false
                    };
                    let jump_item = jumping.pop().expect("checked");
                    let srcs = (jump_item.get_src(), jump_item.get_line_start_item());
                    let skip = BreakItem::new(
                        self.dialect.clone(),
                        srcs.0.clone(),
                        srcs.1.clone(),
                        loop_id,
                    );
                    if jumping.is_empty() {
                        if jump_on_true {
                            let expr = gate.expression.clone_box();
                            gate.expression = Box::new(NotItem::new(
                                self.dialect.clone(),
                                None,
                                gate.get_line_start_item(),
                                expr,
                            ));
                        }
                        gate.on_true.clear();
                        gate.on_false.clear();
                        gate.on_true.push(Box::new(skip));
                    } else if jump_on_true {
                        gate.on_false.push(Box::new(skip));
                    } else {
                        gate.on_true.push(Box::new(skip));
                    }
                    srcs
                };
                let _ = (jump_src, jump_line_start);
                let branch_clone = commands[index].clone_box();
                let mut body: Vec<Box<dyn GraphTargetItem>> = vec![branch_clone];
                body.extend(suffix);
                if !Self::is_unconditional_transfer(body.last().expect("checked").as_ref()) {
                    body.push(Box::new(BreakItem::new(
                        self.dialect.clone(),
                        None,
                        None,
                        loop_id,
                    )));
                }
                commands[index] = Box::new(UniversalLoopItem::new(
                    self.dialect.clone(),
                    commands[index].get_src(),
                    commands[index].get_line_start_item(),
                    new_loop,
                    Some(body),
                ));
                return;
            }
        }
    }
}
