// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleLoop` of `Graph` (split of `Graph.java`): recognizes
//! while/for/do-while shapes from a universal loop's commands
//! and replaces the loop item in the return list.
//!
//! Deviations: `ret.indexOf(loopItem)` (Java identity) becomes
//! a search for the last `UniversalLoopItem` in the list
//! (LIFO handle order makes it the innermost pending loop);
//! the `checkLoop` replacement identity comparison becomes a
//! type comparison (base hook returns a clone).

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{cmd_is_empty, cmd_take_items};
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

fn single_break_id(items: &[Box<dyn GraphTargetItem>]) -> Option<i64> {
    if items.len() == 1 {
        items[0]
            .as_any()
            .downcast_ref::<BreakItem>()
            .map(|br| br.loop_id)
    } else {
        None
    }
}

fn single_continue_id(items: &[Box<dyn GraphTargetItem>]) -> Option<i64> {
    if items.len() == 1 {
        items[0]
            .as_any()
            .downcast_ref::<ContinueItem>()
            .map(|cnt| cnt.loop_id)
    } else {
        None
    }
}

impl Graph {
    /// Position of the innermost universal loop item in a
    /// return list (Java `ret.indexOf(loopItem)` adaptation).
    fn find_loop_item_index(ret: &crate::graph::graph::cmd_list::CmdList) -> Option<usize> {
        ret.borrow()
            .items()
            .iter()
            .rposition(|item| item.as_any().downcast_ref::<UniversalLoopItem>().is_some())
    }

    /// Finalizes a universal loop item (Java `handleLoop`).
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java handleLoop signature and phases"
    )]
    pub fn handle_loop(
        &mut self,
        cx: &mut PrintCx<'_>,
        mut data: LoopLocalData,
        recursion_level: i32,
    ) {
        let Some(current_loop) = data.current_loop.clone() else {
            return;
        };
        let current_id = current_loop.borrow().id;
        let mut commands = cmd_take_items(&data.commands);
        let mut loop_type_found = data.loop_type_found;
        let mut commands_consumed = false;

        self.process_ifs(&mut commands);
        self.process_switches_with_loop(&mut commands, current_id);
        self.process_other(&mut commands, current_id);
        self.check_continue_at_the_end(&mut commands, &current_loop);

        // DoWhile based on precontinue.
        if !loop_type_found && !commands.is_empty() {
            let continue_count = Self::count_continues_commands(&commands, current_id);
            if continue_count > 0 && data.do_while_candidate {
                let precontinue_items = cmd_take_items(&data.precontinue_commands);
                if let Some(ifi_box) = precontinue_items
                    .last()
                    .and_then(|item| item.as_any().downcast_ref::<IfItem>().cloned())
                {
                    let mut expr_list: Vec<Box<dyn GraphTargetItem>> = precontinue_items
                        [..precontinue_items.len() - 1]
                        .iter()
                        .map(|item| item.clone_box())
                        .collect();
                    let invert = single_break_id(&ifi_box.on_true) == Some(current_id)
                        && single_continue_id(&ifi_box.on_false) == Some(current_id);
                    let mut expr = ifi_box.expression.clone_box();
                    if invert {
                        expr = expr.invert(None);
                    }
                    let line_start = expr.base().line_start_item.clone();
                    expr_list.push(expr);
                    if let Some(index) = Self::find_loop_item_index(&data.ret) {
                        data.ret.borrow_mut().remove_at(index);
                        let do_while_box: Box<dyn GraphTargetItem> = Box::new(DoWhileItem::new(
                            self.dialect.clone(),
                            None,
                            line_start,
                            current_loop.clone(),
                            Some(std::mem::take(&mut commands)),
                            Some(expr_list),
                        ));
                        data.li = Some(do_while_box.clone_box());
                        data.ret.borrow_mut().add_at(index, do_while_box);
                        loop_type_found = true;
                        commands_consumed = true;
                    }
                }
            }
        }

        // While loop (condition at the beginning).
        if !loop_type_found
            && !commands.is_empty()
            && commands[0].as_any().downcast_ref::<IfItem>().is_some()
        {
            let ifi = commands[0]
                .as_any()
                .downcast_ref::<IfItem>()
                .expect("checked")
                .clone();
            let mut body_branch: Option<Vec<Box<dyn GraphTargetItem>>> = None;
            let mut inverted = false;
            let mut breakpos2 = false;
            let mut add_break_item: Option<Box<dyn GraphTargetItem>> = None;
            if single_break_id(&ifi.on_true) == Some(current_id) {
                body_branch = Some(ifi.on_false);
                inverted = true;
            } else if single_break_id(&ifi.on_false) == Some(current_id) {
                body_branch = Some(ifi.on_true);
            } else if commands.len() == 2
                && commands[1].as_any().downcast_ref::<BreakItem>().is_some()
                && ifi.on_false.is_empty()
                && !ifi.on_true.is_empty()
            {
                let bi = commands[1].clone_box();
                if ifi.on_true.is_empty() {
                    inverted = true;
                }
                let mut branch: Vec<Box<dyn GraphTargetItem>> = if inverted {
                    ifi.on_false.iter().map(|i| i.clone_box()).collect()
                } else {
                    ifi.on_true.iter().map(|i| i.clone_box()).collect()
                };
                breakpos2 = true;
                let bi_id = bi
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .expect("checked")
                    .loop_id;
                if bi_id != current_id {
                    add_break_item = Some(bi);
                } else if !branch.last().is_some_and(|last| {
                    last.as_any().downcast_ref::<ContinueItem>().is_some()
                        || last.as_any().downcast_ref::<BreakItem>().is_some()
                        || is_exit_item(last.as_ref())
                }) {
                    branch.push(bi);
                }
                body_branch = Some(branch);
            }
            if let Some(mut branch_commands) = body_branch
                && let Some(index) = Self::find_loop_item_index(&data.ret)
            {
                data.ret.borrow_mut().remove_at(index);
                let mut expr = ifi.expression.clone_box();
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
                commands.remove(0);
                if breakpos2 {
                    commands.remove(0);
                }
                branch_commands.extend(commands.iter().map(|item| item.clone_box()));
                commands.clear();
                self.check_continue_at_the_end(&mut branch_commands, &current_loop);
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
                data.ret.borrow_mut().add_at(index, li_box);
                if let Some(break_item) = add_break_item {
                    data.ret.borrow_mut().add_at(index + 1, break_item);
                }
                loop_type_found = true;
                commands_consumed = true;
            }
        }

        if !loop_type_found && !cmd_is_empty(&data.precontinue_commands) {
            commands.extend(cmd_take_items(&data.precontinue_commands));
        }

        // DoWhile (condition at the end).
        if !loop_type_found
            && commands
                .last()
                .is_some_and(|last| last.as_any().downcast_ref::<IfItem>().is_some())
        {
            let ifi = commands
                .last()
                .expect("checked")
                .as_any()
                .downcast_ref::<IfItem>()
                .expect("checked")
                .clone();
            let mut body_branch: Option<Vec<Box<dyn GraphTargetItem>>> = None;
            let mut inverted = false;
            if single_break_id(&ifi.on_true) == Some(current_id) {
                body_branch = Some(ifi.on_false);
                inverted = true;
            } else if single_break_id(&ifi.on_false) == Some(current_id) {
                body_branch = Some(ifi.on_true);
            }
            if let Some(mut branch_commands) = body_branch
                && let Some(index) = Self::find_loop_item_index(&data.ret)
            {
                data.ret.borrow_mut().remove_at(index);
                let mut expr = ifi.expression.clone_box();
                if inverted {
                    expr = expr.invert(None);
                }
                self.check_continue_at_the_end(&mut branch_commands, &current_loop);
                let expr_line_start = expr.base().line_start_item.clone();
                if branch_commands.is_empty() {
                    commands.pop();
                    let mut new_commands = std::mem::take(&mut commands);
                    new_commands.extend(branch_commands);
                    self.check_continue_at_the_end(&mut new_commands, &current_loop);
                    let do_while_box: Box<dyn GraphTargetItem> = Box::new(DoWhileItem::new(
                        self.dialect.clone(),
                        None,
                        expr_line_start,
                        current_loop.clone(),
                        Some(new_commands),
                        Some(vec![expr]),
                    ));
                    data.li = Some(do_while_box.clone_box());
                    data.ret.borrow_mut().add_at(index, do_while_box);
                    commands_consumed = true;
                } else {
                    Self::put_back_loop_item(&data.ret, index, data.loop_item.as_deref());
                }
                loop_type_found = true;
            }
        }

        if !loop_type_found {
            self.check_continue_at_the_end(&mut commands, &current_loop);
        }
        current_loop.borrow_mut().phase = 2;

        // checkLoop replacement hook.
        let mut s_pre_loop = data
            .s_pre_loop
            .take()
            .unwrap_or_else(|| self.create_translate_stack(cx.path));
        if let Some(li) = data.li.as_ref().map(|i| i.clone_box()) {
            let Some(li_loop) = crate::graph::model::loop_item::as_loop_item(li.as_ref()) else {
                return;
            };
            let replaced = self.check_loop_item(
                &data.ret,
                li_loop,
                &*cx.local_data.borrow(),
                cx.loops.as_slice(),
                &*cx.throw_states,
                &mut s_pre_loop,
            );
            let loop_index = Self::find_loop_item_index(&data.ret).or_else(|| {
                data.ret
                    .borrow()
                    .items()
                    .iter()
                    .position(|item| item.as_any().type_id() == li.as_any().type_id())
            });
            match replaced {
                // Java null: the loop item is dropped.
                None => {
                    if let Some(index) = loop_index {
                        data.ret.borrow_mut().remove_at(index);
                    }
                }
                Some(replaced) if replaced.as_any().type_id() != li.as_any().type_id() => {
                    if let Some(index) = loop_index {
                        data.ret.borrow_mut().remove_at(index);
                        data.ret.borrow_mut().add_at(index, replaced);
                    }
                }
                Some(_) => {}
            }
        }

        if !commands_consumed {
            Self::write_back_commands(&data.ret, commands);
        }

        // Hoist the borrow into its own statement: a Ref kept
        // alive by an `if let` scrutinee spans the whole block
        // in Rust, so the nested printGraph walk below (which
        // restores loop phases via borrow_mut, print_graph_tail)
        // would panic "already borrowed". Java reads the field
        // directly with no such restriction.
        let loop_break = current_loop.borrow().loop_break.clone();
        if let Some(loop_break) = loop_break {
            self.print_graph(
                cx,
                &mut s_pre_loop,
                data.part.clone(),
                Some(loop_break),
                Some(data.stop_part.clone()),
                Some(data.stop_part_kind.clone()),
                Some(data.ret.clone()),
                recursion_level + 1,
            );
        }
    }
}
