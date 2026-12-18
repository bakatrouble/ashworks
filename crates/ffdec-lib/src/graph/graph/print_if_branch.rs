// SPDX-License-Identifier: LGPL-3.0-or-later
//! Two-way branch handling of `printGraph` (split of
//! `Graph.java`): common-part detection, always-break loop
//! recovery (second pass), ternar/short-circuit formation,
//! and `IfItem` creation.
//!
//! Documented deviations: `getNotCoerced() ==` identity checks
//! are approximated by type + value equality (Rust clones
//! boxes where Java aliases); `prepareShortCircuitCondition`
//! receives a snapshot of the current output (base hook is
//! identity); branch-stack-resistant tops have no ported
//! implementors yet, so the topBsr path is always empty.

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{
    CmdList, cmd_is_empty_list, cmd_len, cmd_list_new, cmd_pop, cmd_push, cmd_take_items,
};
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

fn continue_loop_id(item: &dyn GraphTargetItem) -> Option<i64> {
    item.as_any()
        .downcast_ref::<ContinueItem>()
        .map(|cont| cont.loop_id)
}

fn last_is_push(list: &CmdList) -> bool {
    // Borrowed read (FLEX-247): cloning the last item here
    // deep-cloned whole branch subtrees per nested if.
    list.borrow()
        .items()
        .last()
        .is_some_and(|last| last.as_any().downcast_ref::<PushItem>().is_some())
}

fn last_is_continue(list: &CmdList) -> Option<i64> {
    list.borrow()
        .items()
        .last()
        .and_then(|last| continue_loop_id(last.as_ref()))
}

impl Graph {
    /// Two-way branch section (Java inline phase of
    /// `printGraph` for `nextParts.size() == 2` non-switch).
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "Java printGraph if/ternar section kept whole"
    )]
    pub fn handle_if_branch(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        current_ret: &mut CmdList,
        ret_local: &mut CmdList,
        expression_stack_join: &mut Option<GraphPartRef>,
        recursion_level: i32,
    ) {
        let Some(code) = self.code.clone() else {
            return;
        };
        // Java passes the live output list (the AVM2
        // override may append a dup setlocal clone).
        let Some(mut expr) = ({
            let local_borrowed = cx.local_data.borrow();
            let mut borrowed = current_ret.borrow_mut();
            self.get_if_expression(&*local_borrowed, stack, borrowed.items_mut())
        }) else {
            return;
        };
        let nps = self.get_next_parts(&*cx.local_data.borrow(), part);
        if nps.len() != 2 {
            return;
        }
        let branches_empty = Rc::ptr_eq(&nps[0], &nps[1]);

        let mut next = self.get_common_part(
            &*cx.local_data.borrow(),
            Some(part),
            &nps,
            cx.loops.as_slice(),
            &*cx.throw_states,
        );

        // Shared terminal-exit candidate (second pass data).
        let mut shared_exit: Option<GraphPartRef> = None;
        {
            let local_borrowed = cx.local_data.borrow();
            if next.is_some()
                && let Some(second_pass) = local_borrowed.second_pass_data()
                && !second_pass.goto_target_ips.is_empty()
                && !second_pass
                    .goto_target_ips
                    .contains(&next.as_ref().expect("checked").borrow().start)
                && self.is_terminal_exit_part(
                    &*local_borrowed,
                    next.as_ref().expect("checked"),
                    &*cx.throw_states,
                )
            {
                for candidate in cx.all_parts {
                    if !second_pass
                        .goto_target_ips
                        .contains(&candidate.borrow().start)
                        || !self.is_terminal_exit_part(
                            &*local_borrowed,
                            candidate,
                            &*cx.throw_states,
                        )
                    {
                        continue;
                    }
                    let mut common = true;
                    for branch in &nps {
                        if !Rc::ptr_eq(branch, candidate)
                            && !leads_to(
                                &*local_borrowed,
                                self,
                                code.as_ref(),
                                branch,
                                candidate,
                                cx.loops.as_slice(),
                                &*cx.throw_states,
                                false,
                            )
                        {
                            common = false;
                            break;
                        }
                    }
                    if common {
                        if shared_exit.is_some() {
                            shared_exit = None;
                            break;
                        }
                        shared_exit = Some(candidate.clone());
                    }
                }
            }
        }

        // Always-break loop recovery (Java inline phase).
        let has_second_pass = cx.local_data.borrow().second_pass_data().is_some();
        if has_second_pass && next.is_some() {
            self.detect_always_break_loops(
                cx,
                state,
                part,
                &nps,
                &mut next,
                &shared_exit,
                current_ret,
                ret_local,
                stop_part,
                stop_part_kind,
                recursion_level,
            );
        }

        let mut true_stack = stack.clone();
        let mut false_stack = stack.clone();
        true_stack.clear();
        false_stack.clear();
        if branches_empty {
            next = Some(nps[0].clone());
        }
        let mut has_on_true = next
            .as_ref()
            .is_none_or(|next_part| !Rc::ptr_eq(next_part, &nps[1]));
        let mut has_on_false = next
            .as_ref()
            .is_none_or(|next_part| !Rc::ptr_eq(next_part, &nps[0]));
        if nps[1].borrow().start >= code.size() || nps[0].borrow().start >= code.size() {
            next = None;
            has_on_true = true;
            has_on_false = true;
        }

        let mut stop2 = stop_part.to_vec();
        let mut kinds2 = stop_part_kind.to_vec();
        if !branches_empty && let Some(next_part) = &next {
            stop2.push(next_part.clone());
            kinds2.push(StopPartKind::BlockClose);
        }

        // Java passes prepareBranchLocalData(localData) for
        // each branch (Graph.java:5528,5533). The base hook is
        // identity; the AVM2 override copies the local scope
        // stack, so a popscope in one branch cannot drain the
        // scope the sibling branch (or the join) still reads.
        let mut on_true = cmd_list_new();
        if !branches_empty && has_on_true {
            let branch_data = self.prepare_branch_local_data(cx.local_data);
            let mut branch_cx = PrintCx {
                has_empty_stack_pops: cx.has_empty_stack_pops,
                found_gotos: &mut *cx.found_gotos,
                part_codes: &mut *cx.part_codes,
                part_code_pos: &mut *cx.part_code_pos,
                visited: &mut *cx.visited,
                local_data: &branch_data,
                all_parts: cx.all_parts,
                loops: &mut *cx.loops,
                throw_states: &mut *cx.throw_states,
                static_operation: cx.static_operation,
                path: cx.path,
            };
            on_true = self.print_graph(
                &mut branch_cx,
                &mut true_stack,
                Some(part.clone()),
                Some(nps[1].clone()),
                Some(stop2.clone()),
                Some(kinds2.clone()),
                None,
                recursion_level + 1,
            );
        }
        let mut on_false = cmd_list_new();
        if !branches_empty && has_on_false {
            let branch_data = self.prepare_branch_local_data(cx.local_data);
            let mut branch_cx = PrintCx {
                has_empty_stack_pops: cx.has_empty_stack_pops,
                found_gotos: &mut *cx.found_gotos,
                part_codes: &mut *cx.part_codes,
                part_code_pos: &mut *cx.part_code_pos,
                visited: &mut *cx.visited,
                local_data: &branch_data,
                all_parts: cx.all_parts,
                loops: &mut *cx.loops,
                throw_states: &mut *cx.throw_states,
                static_operation: cx.static_operation,
                path: cx.path,
            };
            on_false = self.print_graph(
                &mut branch_cx,
                &mut false_stack,
                Some(part.clone()),
                Some(nps[0].clone()),
                Some(stop2),
                Some(kinds2),
                None,
                recursion_level + 1,
            );
        }

        let branches_leave_values =
            true_stack.size() > 0 && true_stack.size() == false_stack.size();
        self.make_all_commands_cmd(&on_true, &mut true_stack);
        self.make_all_commands_cmd(&on_false, &mut false_stack);
        let _ = branches_leave_values;

        let mut add_after_if: Option<Box<dyn GraphTargetItem>> = None;
        if let (Some(true_id), Some(false_id)) =
            (last_is_continue(&on_true), last_is_continue(&on_false))
            && true_id == false_id
        {
            add_after_if = cmd_pop(&on_true);
            let _ = cmd_pop(&on_false);
        }

        let mut made_ternar = false;
        if !cmd_is_empty_list(&on_true)
            && !cmd_is_empty_list(&on_false)
            && last_is_push(&on_true)
            && last_is_push(&on_false)
            && Self::can_be_commaised(on_true.borrow().items())
            && Self::can_be_commaised(on_false.borrow().items())
        {
            let ternar_on_true = self.push_value_as_ternar_branch(&on_true);
            let ternar_on_false = self.push_value_as_ternar_branch(&on_false);
            if let (Some(on_true_value), Some(on_false_value)) = (ternar_on_true, ternar_on_false) {
                let both_single = cmd_len(&on_true) == 1 && cmd_len(&on_false) == 1;
                let top = TernarOpItem::new(
                    self.dialect.clone(),
                    None,
                    cx.local_data.borrow().line_start_instruction(),
                    expr.invert(None),
                    on_true_value,
                    on_false_value,
                );
                let contains_ops = Self::contains_stack_operations(&top);
                stack.push(self.handle_ternar(top));
                if next
                    .as_ref()
                    .is_some_and(|next_part| next_part.borrow().refs.len() == 2)
                    && both_single
                    && !contains_ops
                {
                    expression_stack_join.clone_from(&next);
                }
                made_ternar = true;
            }
        }

        if !made_ternar {
            self.form_if_or_short_circuit(
                cx,
                state,
                stack,
                part,
                current_ret,
                &mut expr,
                &mut on_true,
                &mut on_false,
                &nps,
            );
        }

        if let Some(after) = add_after_if {
            cmd_push(current_ret, after);
        }
        if let Some(next_part) = next {
            state.next_one_part = Some(next_part);
        }
    }

    /// Converts a push-terminated branch list to its ternar
    /// operand (Java inline phase): single push unwraps, longer
    /// lists become comma expressions with the push replaced
    /// by its value.
    fn push_value_as_ternar_branch(&self, list: &CmdList) -> Option<Box<dyn GraphTargetItem>> {
        let mut items = cmd_take_items(list);
        let last_item = items.last()?;
        let push = last_item.as_any().downcast_ref::<PushItem>()?;
        let value = push.value()?.clone_box();
        if items.len() > 1 {
            let at = items.len() - 1;
            items[at] = value.clone_box();
            Some(Box::new(
                crate::graph::model::comma_expression_item::CommaExpressionItem::new(
                    self.dialect.clone(),
                    None,
                    None,
                    items,
                ),
            ))
        } else {
            Some(value)
        }
    }

    /// Replaces a ternar with a custom value (Java `handleTernar`
    /// hook; base identity).
    #[must_use]
    pub fn base_handle_ternar(&self, ternar: TernarOpItem) -> Box<dyn GraphTargetItem> {
        Box::new(ternar)
    }
}
