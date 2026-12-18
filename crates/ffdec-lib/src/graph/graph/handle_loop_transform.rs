// SPDX-License-Identifier: LGPL-3.0-or-later
//! While/for and do-while-at-end transforms of
//! `handleLoop` (split of `Graph.java` handleLoop into
//! submodule parts for the layout cap; the driver stays
//! in `handle_loop.rs`).

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{cmd_is_empty, cmd_take_items};
use crate::graph::graph::handle_loop::single_break_id;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::while_item::WhileItem;
use crate::ir::node::Node;

impl Graph {
    /// While/for transform of `handleLoop` (split of
    /// `Graph.java` handleLoop into
    /// `handle_loop_transform.rs` for the layout cap):
    /// branch selection reads the leading `IfItem` by
    /// reference and moves the chosen branch out only
    /// when transforming (FLEX-257). Returns
    /// `(loop_type_found, commands_consumed)`.
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java handleLoop while phase, kept whole"
    )]
    pub(crate) fn handle_loop_while_transform(
        &mut self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        data: &mut LoopLocalData,
        current_id: i64,
        current_loop: &LoopRef,
    ) -> (bool, bool) {
        let mut loop_type_found = false;
        let mut commands_consumed = false;
        if !commands.is_empty() && commands[0].as_any().downcast_ref::<IfItem>().is_some() {
            // Java aliases the IfItem and only reads its
            // branches to choose the loop body; deep-cloning
            // it here cloned both branches plus the
            // expression just to discard most of the copy
            // (FLEX-257). Read by reference and move the
            // chosen branch out only when transforming.
            let mut inverted = false;
            let mut breakpos2 = false;
            let mut add_break_item: Option<Box<dyn GraphTargetItem>> = None;
            let mut branch_is_true: Option<bool> = None;
            {
                let ifi = commands[0]
                    .as_any()
                    .downcast_ref::<IfItem>()
                    .expect("checked");
                if single_break_id(&ifi.on_true) == Some(current_id) {
                    branch_is_true = Some(false);
                    inverted = true;
                } else if single_break_id(&ifi.on_false) == Some(current_id) {
                    branch_is_true = Some(true);
                } else if commands.len() == 2
                    && commands[1].as_any().downcast_ref::<BreakItem>().is_some()
                    && ifi.on_false.is_empty()
                    && !ifi.on_true.is_empty()
                {
                    breakpos2 = true;
                    branch_is_true = Some(false);
                }
            }
            if let Some(branch_is_true) = branch_is_true
                && let Some(index) = Self::find_loop_item_index(&data.ret)
            {
                data.ret.borrow_mut().remove_at(index);
                let mut expr = commands[0]
                    .as_any()
                    .downcast_ref::<IfItem>()
                    .expect("checked")
                    .expression
                    .clone_box();
                if inverted {
                    expr =
                        if crate::graph::graph::handle_loop_tail::is_logical_op_item(expr.as_ref())
                        {
                            expr.invert(None)
                        } else {
                            Box::new(NotItem::new(
                                self.dialect.clone(),
                                None,
                                expr.base().line_start_item.clone(),
                                expr,
                            ))
                        };
                }
                // Move the chosen branch out of the IfItem
                // (the husk is removed with commands[0] below).
                let mut branch_commands: Vec<Box<dyn GraphTargetItem>> = {
                    let ifi_mut = commands[0]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    if breakpos2 {
                        if inverted {
                            std::mem::take(&mut ifi_mut.on_false)
                        } else {
                            std::mem::take(&mut ifi_mut.on_true)
                        }
                    } else if branch_is_true {
                        std::mem::take(&mut ifi_mut.on_true)
                    } else {
                        std::mem::take(&mut ifi_mut.on_false)
                    }
                };
                if breakpos2 {
                    let bi = commands[1].clone_box();
                    let bi_id = bi
                        .as_any()
                        .downcast_ref::<BreakItem>()
                        .expect("checked")
                        .loop_id;
                    if bi_id != current_id {
                        add_break_item = Some(bi);
                    } else if !branch_commands.last().is_some_and(|last| {
                        last.as_any().downcast_ref::<ContinueItem>().is_some()
                            || last.as_any().downcast_ref::<BreakItem>().is_some()
                            || is_exit_item(last.as_ref())
                    }) {
                        branch_commands.push(bi);
                    }
                }
                commands.remove(0);
                if breakpos2 {
                    commands.remove(0);
                }
                branch_commands.append(commands);
                commands.clear();
                self.check_continue_at_the_end(&mut branch_commands, current_loop);
                let mut final_commands: Vec<Box<dyn GraphTargetItem>> = Vec::new();
                if !cmd_is_empty(&data.precontinue_commands) {
                    let continue_count =
                        Self::count_continues_commands(&branch_commands, current_id);
                    if continue_count == 0 {
                        let pre = cmd_take_items(&data.precontinue_commands);
                        branch_commands.extend(pre);
                    } else if continue_count == 1
                        && branch_commands.last().is_some_and(|last| {
                            last.as_any().downcast_ref::<BreakItem>().is_some()
                                || last.as_any().downcast_ref::<ContinueItem>().is_some()
                                || is_exit_item(last.as_ref())
                        })
                    {
                        let pre = cmd_take_items(&data.precontinue_commands);
                        Self::insert_into_first_continue_list(
                            &mut branch_commands,
                            current_id,
                            pre,
                        );
                    }
                    final_commands.extend(cmd_take_items(&data.precontinue_commands));
                }
                let li_box: Box<dyn GraphTargetItem> = if final_commands.is_empty() {
                    Box::new(WhileItem::new(
                        self.dialect.clone(),
                        expr.base().src.clone(),
                        expr.base().line_start_item.clone(),
                        current_loop.clone(),
                        Some(vec![expr]),
                        Some(branch_commands),
                    ))
                } else {
                    Box::new(ForItem::new(
                        self.dialect.clone(),
                        expr.base().src.clone(),
                        expr.base().line_start_item.clone(),
                        current_loop.clone(),
                        None,
                        expr.clone_box(),
                        Some(final_commands),
                        Some(branch_commands),
                    ))
                };
                data.li = Some(li_box.clone_box());
                data.ret
                    .borrow_mut()
                    .add_at(index, Node::from_legacy(li_box));
                if let Some(break_item) = add_break_item {
                    data.ret
                        .borrow_mut()
                        .add_at(index + 1, Node::from_legacy(break_item));
                }
                loop_type_found = true;
                commands_consumed = true;
            }
        }

        (loop_type_found, commands_consumed)
    }

    /// Do-while-at-end transform of `handleLoop` (split
    /// as above): reads the trailing `IfItem` by
    /// reference and moves the chosen branch out only
    /// when transforming (FLEX-257). Returns
    /// `(loop_type_found, commands_consumed)`.
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java handleLoop do-while phase, kept whole"
    )]
    pub(crate) fn handle_loop_dowhile_transform(
        &mut self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        data: &mut LoopLocalData,
        current_id: i64,
        current_loop: &LoopRef,
    ) -> (bool, bool) {
        let mut loop_type_found = false;
        let mut commands_consumed = false;
        if commands
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<IfItem>().is_some())
        {
            // Read by reference and move the chosen branch
            // out only when transforming (see While above).
            let mut branch_is_true: Option<bool> = None;
            let mut inverted = false;
            {
                let ifi = commands
                    .last()
                    .expect("checked")
                    .as_any()
                    .downcast_ref::<IfItem>()
                    .expect("checked");
                if single_break_id(&ifi.on_true) == Some(current_id) {
                    branch_is_true = Some(false);
                    inverted = true;
                } else if single_break_id(&ifi.on_false) == Some(current_id) {
                    branch_is_true = Some(true);
                }
            }
            if let Some(branch_is_true) = branch_is_true
                && let Some(index) = Self::find_loop_item_index(&data.ret)
            {
                data.ret.borrow_mut().remove_at(index);
                let mut expr = commands
                    .last()
                    .expect("checked")
                    .as_any()
                    .downcast_ref::<IfItem>()
                    .expect("checked")
                    .expression
                    .clone_box();
                if inverted {
                    expr = expr.invert(None);
                }
                let mut branch_commands: Vec<Box<dyn GraphTargetItem>> = {
                    let ifi_mut = commands
                        .last_mut()
                        .expect("checked")
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    if branch_is_true {
                        std::mem::take(&mut ifi_mut.on_true)
                    } else {
                        std::mem::take(&mut ifi_mut.on_false)
                    }
                };
                self.check_continue_at_the_end(&mut branch_commands, current_loop);
                let expr_line_start = expr.base().line_start_item.clone();
                if branch_commands.is_empty() {
                    commands.pop();
                    let mut new_commands = std::mem::take(commands);
                    new_commands.extend(branch_commands);
                    self.check_continue_at_the_end(&mut new_commands, current_loop);
                    let do_while_box: Box<dyn GraphTargetItem> = Box::new(DoWhileItem::new(
                        self.dialect.clone(),
                        None,
                        expr_line_start,
                        current_loop.clone(),
                        Some(new_commands),
                        Some(vec![expr]),
                    ));
                    data.li = Some(do_while_box.clone_box());
                    data.ret
                        .borrow_mut()
                        .add_at(index, Node::from_legacy(do_while_box));
                    commands_consumed = true;
                } else {
                    Self::put_back_loop_item(&data.ret, index, data.loop_item.as_deref());
                }
                loop_type_found = true;
            }
        }

        (loop_type_found, commands_consumed)
    }
}
