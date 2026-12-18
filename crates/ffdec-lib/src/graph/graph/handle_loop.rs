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
use crate::graph::model::if_item::IfItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::ir::node::Node;

pub(crate) fn single_break_id(items: &[Box<dyn GraphTargetItem>]) -> Option<i64> {
    if items.len() == 1 {
        items[0]
            .as_any()
            .downcast_ref::<BreakItem>()
            .map(|br| br.loop_id)
    } else {
        None
    }
}

pub(crate) fn single_continue_id(items: &[Box<dyn GraphTargetItem>]) -> Option<i64> {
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
    pub(crate) fn find_loop_item_index(
        ret: &crate::graph::graph::cmd_list::CmdList,
    ) -> Option<usize> {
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
                let mut precontinue_items = cmd_take_items(&data.precontinue_commands);
                // Read the trailing IfItem by reference and
                // move the prefix items below instead of
                // deep-cloning them (FLEX-257).
                let trailing = precontinue_items.last().and_then(|item| {
                    item.as_any().downcast_ref::<IfItem>().map(|ifi| {
                        let invert = single_break_id(&ifi.on_true) == Some(current_id)
                            && single_continue_id(&ifi.on_false) == Some(current_id);
                        let mut expr = ifi.expression.clone_box();
                        if invert {
                            expr = expr.invert(None);
                        }
                        let line_start = expr.base().line_start_item.clone();
                        (expr, line_start)
                    })
                });
                if let Some((expr, line_start)) = trailing
                    && let Some(index) = Self::find_loop_item_index(&data.ret)
                {
                    data.ret.borrow_mut().remove_at(index);
                    precontinue_items.pop();
                    let mut expr_list = precontinue_items;
                    expr_list.push(expr);
                    let do_while_box: Box<dyn GraphTargetItem> = Box::new(DoWhileItem::new(
                        self.dialect.clone(),
                        None,
                        line_start,
                        current_loop.clone(),
                        Some(std::mem::take(&mut commands)),
                        Some(expr_list),
                    ));
                    data.li = Some(do_while_box.clone_box());
                    data.ret
                        .borrow_mut()
                        .add_at(index, Node::from_legacy(do_while_box));
                    loop_type_found = true;
                    commands_consumed = true;
                }
            }
        }

        // While loop (condition at the beginning).
        if !loop_type_found {
            let (found, consumed) = self.handle_loop_while_transform(
                &mut commands,
                &mut data,
                current_id,
                &current_loop,
            );
            loop_type_found = found;
            if consumed {
                commands_consumed = true;
            }
        }

        if !loop_type_found && !cmd_is_empty(&data.precontinue_commands) {
            commands.extend(cmd_take_items(&data.precontinue_commands));
        }

        // DoWhile (condition at the end).
        if !loop_type_found {
            let (found, consumed) = self.handle_loop_dowhile_transform(
                &mut commands,
                &mut data,
                current_id,
                &current_loop,
            );
            loop_type_found = found;
            if consumed {
                commands_consumed = true;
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
        // Borrowed instead of deep-cloned (FLEX-257): the
        // hook reads the loop item; the returned
        // replacement (if any) is owned by the caller path
        // below exactly as before.
        if let Some(li) = data.li.as_deref() {
            let Some(li_loop) = crate::graph::model::loop_item::as_loop_item(li) else {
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
                        data.ret
                            .borrow_mut()
                            .add_at(index, Node::from_legacy(replaced));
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
